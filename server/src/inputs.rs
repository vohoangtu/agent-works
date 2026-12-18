use std::{
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use rusqlite::{Connection, TransactionBehavior::Immediate, params};
use uuid::Uuid;

use crate::{
    Studio,
    error::{Error, Result},
    files::{atomic_write, attachment_path, open_dir, open_regular_at, private_dir, validate_name},
    model::Input,
    store::{find_input, list_inputs, now, require_case, require_idle, touch_case},
};

pub(crate) const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_PREVIEW: usize = 256 * 1024;

impl Studio {
    pub(crate) fn inputs(&self, id: Uuid) -> Result<Vec<Input>> {
        list_inputs(&self.db()?, id)
    }

    pub(crate) fn upload(
        &self,
        case_id: Uuid,
        files: Vec<(String, axum::body::Bytes)>,
    ) -> Result<Vec<Input>> {
        if files.is_empty() {
            return Err(Error::invalid("Chọn ít nhất một tệp."));
        }
        let created_at = now();
        let mut additions = Vec::with_capacity(files.len());
        for (name, bytes) in files {
            validate_name(&name)?;
            if bytes.len() > MAX_FILE {
                return Err(Error::TooLarge);
            }
            additions.push((
                Input {
                    id: Uuid::new_v4(),
                    name,
                    source: None,
                    size: Some(bytes.len() as u64),
                    created_at: created_at.clone(),
                },
                Some(bytes),
            ));
        }
        self.add_inputs(case_id, additions)
    }

    pub(crate) fn attach_folder(&self, case_id: Uuid, source: String) -> Result<Input> {
        let path = Path::new(&source);
        self.open_attachment(path)?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::invalid("Tên thư mục không hợp lệ."))?;
        validate_name(name)?;
        let input = Input {
            id: Uuid::new_v4(),
            name: name.to_owned(),
            source: Some(source),
            size: None,
            created_at: now(),
        };
        Ok(self.add_inputs(case_id, vec![(input, None)])?.remove(0))
    }

    fn add_inputs(
        &self,
        case_id: Uuid,
        additions: Vec<(Input, Option<axum::body::Bytes>)>,
    ) -> Result<Vec<Input>> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        require_case(&txn, case_id)?;
        require_idle(&txn, case_id)?;
        let workspace = self.workspace(case_id);
        let inputs = workspace.join("inputs");
        open_dir(&inputs)?;
        let stage = tempfile::tempdir_in(self.0.config.data_dir.join("runs"))?;
        let mut records = Vec::with_capacity(additions.len());
        for (input, bytes) in additions {
            let dir = stage.path().join(input.id.to_string());
            fs::create_dir(&dir)?;
            if let Some(bytes) = bytes {
                atomic_write(&dir.join(&input.name), &bytes)?;
            }
            txn.execute(
                "INSERT INTO inputs VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    input.id,
                    case_id,
                    input.name,
                    input.source,
                    input.size,
                    input.created_at
                ],
            )?;
            records.push(input);
        }
        touch_case(&txn, case_id, &now())?;

        let mut moved = Vec::new();
        let commit = (|| -> Result<()> {
            for input in &records {
                let name = input.id.to_string();
                let target = inputs.join(&name);
                fs::rename(stage.path().join(name), &target)?;
                moved.push(target);
            }
            File::open(inputs)?.sync_all()?;
            txn.commit()?;
            Ok(())
        })();
        if commit.is_err() {
            for target in moved {
                let _ = fs::remove_dir_all(target);
            }
        }
        commit?;
        Ok(records)
    }

    pub(crate) fn preview(&self, case_id: Uuid, id: Uuid, path: Option<String>) -> Result<String> {
        let input = find_input(&self.db()?, case_id, id)?;
        let file = match (&input.source, path) {
            (Some(source), Some(path)) => {
                let relative = Path::new(&path);
                if relative.as_os_str().is_empty()
                    || !relative
                        .components()
                        .all(|part| matches!(part, Component::Normal(_)))
                {
                    return Err(Error::invalid("Đường dẫn phải nằm trong thư mục tài liệu."));
                }
                open_regular_at(&self.open_attachment(Path::new(source))?, relative)
            }
            (None, None) => {
                let workspace = open_dir(&self.workspace(case_id))?;
                open_regular_at(&workspace, &input.relative_path())
            }
            _ => return Err(Error::invalid("Chọn tệp cần xem trong tài liệu.")),
        }
        .map_err(|_| Error::invalid("Tệp không đọc được hoặc là đường dẫn liên kết."))?;
        let mut bytes = Vec::new();
        file.take((MAX_PREVIEW + 1) as u64)
            .read_to_end(&mut bytes)?;
        if bytes.len() > MAX_PREVIEW {
            return Err(Error::TooLarge);
        }
        let text = String::from_utf8(bytes)
            .map_err(|_| Error::invalid("Chỉ xem nhanh tệp văn bản UTF-8."))?;
        if text.contains('\0') {
            return Err(Error::invalid("Chỉ xem nhanh tệp văn bản UTF-8."));
        }
        Ok(text)
    }

    pub(crate) fn remove_input(&self, case_id: Uuid, id: Uuid) -> Result<()> {
        let mut db = self.db()?;
        let txn = db.transaction_with_behavior(Immediate)?;
        find_input(&txn, case_id, id)?;
        require_idle(&txn, case_id)?;
        let inputs = self.workspace(case_id).join("inputs");
        open_dir(&inputs)?;
        let original = inputs.join(id.to_string());
        let trash = self.input_trash(case_id);
        private_dir(&trash)?;
        let staged = trash.join(id.to_string());
        txn.execute("DELETE FROM inputs WHERE id = ?1", [id])?;
        touch_case(&txn, case_id, &now())?;
        fs::rename(&original, &staged)?;
        let commit = (|| -> Result<()> {
            File::open(&inputs)?.sync_all()?;
            File::open(&trash)?.sync_all()?;
            txn.commit()?;
            Ok(())
        })();
        if let Err(error) = commit {
            fs::rename(staged, original)?;
            return Err(error);
        }
        // A failed cleanup leaves an unreferenced directory outside the workspace.
        let _ = fs::remove_dir_all(staged);
        Ok(())
    }

    fn input_trash(&self, case: Uuid) -> PathBuf {
        self.0
            .config
            .data_dir
            .join("input-trash")
            .join(case.to_string())
    }

    pub(crate) fn recover_inputs(&self, db: &Connection) -> Result<()> {
        let mut stmt = db.prepare("SELECT id FROM cases")?;
        let cases = stmt.query_map([], |row| row.get::<_, Uuid>(0))?;
        for case in cases {
            let case = case?;
            let inputs = self.workspace(case).join("inputs");
            open_dir(&inputs)?;
            let ids = list_inputs(db, case)?
                .into_iter()
                .map(|input| input.id)
                .collect::<std::collections::HashSet<_>>();
            let trash = self.input_trash(case);
            if trash.exists() {
                for entry in fs::read_dir(&trash)? {
                    let entry = entry?;
                    if input_id(&entry).is_some_and(|id| ids.contains(&id)) {
                        fs::rename(entry.path(), inputs.join(entry.file_name()))?;
                    } else {
                        fs::remove_dir_all(entry.path())?;
                    }
                }
                File::open(&trash)?.sync_all()?;
            }
            for entry in fs::read_dir(&inputs)? {
                let entry = entry?;
                if input_id(&entry).is_some_and(|id| !ids.contains(&id)) {
                    fs::remove_dir_all(entry.path())?;
                }
            }
            File::open(&inputs)?.sync_all()?;
        }
        Ok(())
    }

    pub(crate) fn open_attachment(&self, source: &Path) -> Result<File> {
        attachment_path(source, &self.0.config.attachment_root, &self.0.protected)
    }
}

fn input_id(entry: &fs::DirEntry) -> Option<Uuid> {
    Uuid::parse_str(entry.file_name().to_str()?).ok()
}

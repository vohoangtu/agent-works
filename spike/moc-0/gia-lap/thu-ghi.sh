#!/bin/sh
# Thử quyền ghi trong sandbox: in thư mục hiện tại, thử ghi vào inputs/ và sửa tuzygent.toml.
echo "VITRI pwd=$(pwd) HOME=$HOME pid1=$(cat /proc/1/comm)" >> vi-tri.log
echo da-ghi > inputs/agent-ghi-vao.txt && echo "GHI_INPUTS=OK" >> vi-tri.log || echo "GHI_INPUTS=LOI" >> vi-tri.log
echo "# agent sua" >> tuzygent.toml && echo "SUA_TOML=OK" >> vi-tri.log || echo "SUA_TOML=LOI" >> vi-tri.log
echo '[{"id":"ST-1","title":"t","command_or_prompt":"c","expected_verification":"v","depends_on":[]}]'

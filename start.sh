#!/bin/bash
set -eu
umask 077
cd "$(dirname "$0")"
if [[ "${1:-}" == --assistant ]]; then
  read -r -s -p 'DeepSeek API key: ' DEEPSEEK_API_KEY
  echo
  export DEEPSEEK_API_KEY
fi
exec ./target/release/onehealth-web

#!/usr/bin/env bash
# usage: press.sh btn [btn...]  (2 s apart)
for b in "$@"; do
  py -3.12 -I G:/ak/tools/pad_input.py G:/gta6-run/pad $b >/dev/null
  sleep 2
done

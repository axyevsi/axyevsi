#!/bin/bash
# gen_splash.sh — фон меню загрузчика axyevsi (1024x768, палитра wine)
set -e
F=/opt/axyroot/usr/share/fonts/truetype/infinix/InfinixDisplay-Regular.ttf
LOGO=/opt/axyroot/usr/share/axyevsi/logo.png
OUT=${1:-/tmp/splash.png}
magick -size 1024x768 gradient:'#2A0B15'-'#0D0308' \
  -fill '#A83D5A33' -draw 'circle 900,700 900,470' \
  -fill '#D98A9B1F' -draw 'circle 1000,780 1000,590' \
  -fill '#7A1F3D40' -draw 'circle 720,800 720,640' \
  -fill '#00000055' -draw 'rectangle 0,0 640,768' \
  \( "$LOGO" -resize 170x170 \) -geometry +690+120 -composite \
  -font "$F" -fill '#F2D9E0' -pointsize 56 -annotate +678+370 'AXYEVSI' \
  -fill '#D98A9B' -pointsize 24 -annotate +680+408 '0.2.2  ·  wine' \
  -fill '#D98A9B66' -draw 'line 680,432 972,432' \
  -fill '#F2D9E0' -pointsize 21 -annotate +680+474 'Установка на диск' \
  -fill '#D98A9B' -pointsize 18 -annotate +680+508 'Live-режим · Безопасный' \
  -fill '#D98A9B88' -pointsize 18 -annotate +680+700 '↑ ↓ выбор · Enter загрузка' \
  "$OUT"
echo "splash -> $OUT"

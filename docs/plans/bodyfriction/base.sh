#!/bin/zsh
cd ~/Projects/pixel-game-4-bodyfriction
export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
source /tmp/bb-wait.sh && gpuwait
B=${BIN:-/tmp/bodyfriction/bin-base}
T=perl\ -e\ 'alarm\ shift;\ exec\ @ARGV'
out=/tmp/bodyfriction/$1
mkdir -p $out
PLATE=40,9 ECCENTRIC=0.2,10 PARK=8 LOCK=1 perl -e 'alarm shift; exec @ARGV' 600 $B > $out/plate-ecc-lock1.txt 2>&1
PLATE=40,9 ECCENTRIC=0.2,10 PARK=8 LOCK=0 FRICTION=1 perl -e 'alarm shift; exec @ARGV' 600 $B > $out/plate-ecc-lock0.txt 2>&1
PARK=20 DRIVE=0 LOCK=1 perl -e 'alarm shift; exec @ARGV' 900 $B > $out/tank-x2.5-park.txt 2>&1
SCALE=10 PARK=20 DRIVE=0 LOCK=1 perl -e 'alarm shift; exec @ARGV' 900 $B > $out/tank-x10-park.txt 2>&1
SLIDE=2 PLATE=40,9 PARK=6 LOCK=1 perl -e 'alarm shift; exec @ARGV' 600 $B > $out/slide-lock1.txt 2>&1
SLIDE=2 PLATE=40,9 PARK=6 LOCK=0 FRICTION=0 perl -e 'alarm shift; exec @ARGV' 600 $B > $out/slide-lock0.txt 2>&1
SLIDE=2 PLATE=40,9 PARK=6 LOCK=0 FRICTION=1 perl -e 'alarm shift; exec @ARGV' 600 $B > $out/slide-lock0-fr1.txt 2>&1
echo done

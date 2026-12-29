#!/bin/bash
# Achar o tumulo (#194) voltando de longe, com o chunk do tumulo fora da memoria ate o dono chegar (/home, portal),
# chao de lama e um barril na coluna do tumulo.
source "$(dirname "$0")/lib.sh"
servidor graves
L="$W/Ana.log"
espera() { local n=$(($1 * 4)); shift; for _ in $(seq $n); do "$@" && return; sleep 0.25; done; return 1; }
desde() { tail -n +$(($1 + 1)) "$L" | grep -q -- "$2"; }

bot Ana "wait 14; respawn; wait 45; quit"
c "gamemode survival Ana"; c "give Ana minecraft:dirt 5"; c "tp Ana 2000.5 205 2000.5"; sleep 4
c "fill 1990 200 1990 2040 203 2010 minecraft:mud"; c "setblock 2000 203 2000 minecraft:barrel"; sleep 1
c "kill Ana"; espera 15 grep -q RESPAWNING "$L"
# Longe, sem ninguem por perto, o chunk sai da memoria
confere "o chunk do tumulo descarregou" espera 40 nao bloco "2000 203 2000" minecraft:barrel
N=$(wc -l < "$L"); c "tp Ana 2030.5 204 2000.5"
confere "a seta aponta para la" espera 4 desde "$N" "BAR.*30 blocos"
confere "o feixe acende logo, na lama" espera 5 desde "$N" "^BLOCK [0-9]* 203 [0-9]* "
confere "o barril nao vira outro bloco" nao desde "$N" "^BLOCK 2000 203 2000 "
fim

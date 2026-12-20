#!/bin/bash
# Pa de Terreno descartavel (claims): jogada fora (Q na mao, Q no inventario ou arrastada para fora da
# janela) ela some, sem cair no chao, e o /claim pa entrega outra. Em bau continua proibida. A pa de
# ouro comum cai no chao como sempre.
source "$(dirname "$0")/lib.sh"
servidor claims
bot Eve "wait 8; chat passo-0; wait 8; drop; wait 2; chat passo-1; wait 8
; cmd claim pa; wait 2; chat passo-2; wait 4; drop; wait 2; chat passo-3; wait 6
; cmd claim pa; wait 2; click 36 0 4; wait 2; chat passo-4; wait 6
; cmd claim pa; wait 2; click 36 0 0; wait 1; click -999 0 0; wait 2; chat passo-5; wait 6
; cmd claim pa; wait 2; slot 1; wait 1; place 2 120 0 1 0; wait 2; click 54 0 1; wait 1; closewin; wait 2; chat passo-6; wait 20; quit"
c "gamemode survival Eve"; c "tp Eve 0.5 120 0.5"
c "fill -6 119 -6 6 119 6 minecraft:stone"; c "fill -6 120 -6 6 125 6 minecraft:air"; c "setblock 2 120 0 minecraft:chest"
passo() { for _ in $(seq 80); do grep -q "SENT passo-$1" "$W/Eve.log" && return 0; sleep 0.5; done; return 1; }
pas() { tem "clear Eve minecraft:golden_shovel 0" "Found $1 "; }
chao() { tem "execute as @e[type=minecraft:item] run data get entity @s" golden_shovel; }   # so a pa: galinha bota ovo
sumiu() { [ "$(grep -c "^BAR .*Pa de Terreno sumiu" "$W/Eve.log")" -ge "$1" ]; }

passo 0; c "item replace entity Eve weapon.mainhand with minecraft:golden_shovel"
passo 1; confere "a pa de ouro comum cai no chao" chao
c "kill @e[type=minecraft:item]"; c "clear Eve"; sleep 1; confere "chao limpo antes do teste" nao chao
passo 2; confere "/claim pa entrega a pa" pas 1
passo 3; confere "Q na mao: a pa sumiu do inventario" nao pas 1
confere "Q na mao: nada no chao" nao chao
confere "Q na mao: o jogador foi avisado" sumiu 1
passo 4; confere "Q no inventario: o /claim pa deu outra e ela sumiu" sumiu 2
confere "Q no inventario: nao ficou pa nenhuma" nao pas 1
confere "Q no inventario: nada no chao" nao chao
passo 5; confere "arrastar para fora: o /claim pa deu outra e ela sumiu" sumiu 3
confere "arrastar para fora: nao ficou pa nenhuma" nao pas 1
confere "arrastar para fora: nada no chao" nao chao
passo 6; confere "o bau abriu" grep -q "^WINDOW " "$W/Eve.log"
confere "bau: a pa continua com o jogador" pas 1
confere "bau: o jogador foi avisado" grep -q "^BAR .*nao pode ser guardada" "$W/Eve.log"
confere "bau: continua vazio" nao tem "data get block 2 120 0" golden_shovel
fim

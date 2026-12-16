#!/bin/bash
# Visualizacao de terrenos (claims): daltonismo, cla, /claim ver, adjacentes + smooth e protecao real.
source "$(dirname "$0")/lib.sh"
servidor claims clans

# Piso solido plano e limpeza de ar em 2 blocos (< 32.768 blocos cada) ao redor de (0, 120, 0).
c "fill -50 119 -30 50 119 30 minecraft:stone"
c "fill -50 120 -30 0 125 30 minecraft:air"
c "fill 1 120 -30 50 125 30 minecraft:air"
c "adjustclaimblocks Alice 10000"
c "adjustclaimblocks Bob 10000"
c "adjustclaimblocks Eve 10000"

# Cada bot cria 2 terrenos (6 no total, dentro do raio) e valida /claim ver ligado -> desligado -> /claim pa.
MCBOT_META=1 bot Alice "wait 4; cmd clan create MVT Minevates; wait 2; cmd clan invite Bob; wait 4; cmd claim 5; wait 8; cmd claim 5; wait 16; cmd claim ver; wait 4; counts; cmd claim ver; wait 3; counts; slot 0; cmd claim pa; wait 2; drop; wait 2; counts; wait 2; quit"
c "op Alice"; c "tp Alice 0.5 120 -20.5"; c "gamemode creative Alice"

bot Bob "wait 10; cmd clan join MVT; wait 2; cmd claim 5; wait 8; cmd claim 5; wait 12; dig 0 119 -20; wait 25; quit"
c "op Bob"; c "tp Bob 20.5 120 0.5"; c "gamemode creative Bob"

bot Eve "wait 10; cmd claim 5; wait 8; cmd claim 5; wait 35; quit"
c "op Eve"; c "tp Eve 40.5 120 0.5"; c "gamemode creative Eve"

# Segunda leva de terrenos (2o terreno de cada bot) apos 15 s
sleep 16
c "tp Alice -20.5 120 -20.5"
c "tp Bob 20.5 120 20.5"
c "tp Eve 40.5 120 -20.5"

# Alice passeia pelos terrenos de Bob (cla) e Eve (outro) para validar a action bar e volta ao centro
sleep 10
c "tp Alice 20.5 120 0.5"; sleep 2
c "tp Alice 40.5 120 0.5"; sleep 2
c "tp Alice 0.5 120 -20.5"

# Antes do dig do Bob (~32s do roteiro), posiciona Bob a 2 blocos da divisa do terreno da Alice
sleep 2
c "tp Bob 0.5 120 -18.5"

sleep 26

confere "action bar mostra cla MVT e dono Bob" grep -qE "\[Cla .*MVT.*\]" "$W/Alice.log"
confere "action bar mostra Outro e dona Eve" grep -qE "\[Outro\].*Eve" "$W/Alice.log"
confere "comando /claim ver liga e desliga" grep -q "Visualizacao de terrenos ligada" "$W/Alice.log"
confere "comando /claim ver desliga" grep -q "Visualizacao de terrenos desligada" "$W/Alice.log"
confere "particulas smooth enviadas com /claim ver ligado" grep -qE "COUNTS .*particles=[1-9]" "$W/Alice.log"
confere "sem particulas apos /claim ver desligado" bash -c 'line=$(grep "COUNTS " "$1" | sed -n "2p"); [ -n "$line" ] && ! echo "$line" | grep -q "particles="' _ "$W/Alice.log"
confere "Bob do cla nao quebra no terreno da Alice sem /trust clan (ao alcance)" bloco "0 119 -20" minecraft:stone
confere "Pa de Terreno entregue por /claim pa" grep -q "Pa de Terreno" "$W/Alice.log"
confere "Pa de Terreno bloqueada para drop" grep -q "nao pode ser dropada" "$W/Alice.log"
fim

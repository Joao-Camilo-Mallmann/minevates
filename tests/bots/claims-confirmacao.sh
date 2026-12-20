#!/bin/bash
# Confirmacoes (claims): o botao do /claim apagar so apaga o terreno que a pergunta mostrou, o botao
# do /claim max so cria a previa da propria mensagem, e um tamanho acima do maximo nao cria nada.
source "$(dirname "$0")/lib.sh"
servidor claims

# Com 2 milhoes de blocos, o maior terreno e sempre o limite de 1.024 de lado: a previa feita em
# (5000, 0) vai de 4488, -512, e o botao dela manda /claim confirmar 1024,4488,-512,overworld.
bot Alice "wait 8; cmd tp Alice 0.5 120 0.5; wait 2; cmd claim criar 11; wait 2; cmd tp Alice 40.5 120 0.5; wait 2; cmd claim criar 12; wait 2
; cmd tp Alice 0.5 120 0.5; wait 2; cmd claim apagar; wait 1; cmd tp Alice 40.5 120 0.5; wait 2; chat passo-1; wait 1; cmd claim apagar confirmar 1; wait 2; chat passo-2; wait 1
; cmd claim apagar; wait 1; cmd claim cancelar; wait 1; cmd claim apagar confirmar 2; wait 2; chat passo-3; wait 1
; cmd tp Alice 0.5 120 0.5; wait 2; cmd claim apagar; wait 1; cmd claim apagar confirmar 1; wait 2; chat passo-4; wait 1; cmd claimslist; wait 2; chat passo-5; wait 1
; cmd tp Alice 5000.5 120 0.5; wait 3; cmd claim max; wait 3; cmd tp Alice 5000.5 120 3000.5; wait 3; cmd claim max; wait 2; chat passo-6; wait 1
; cmd claim confirmar 1024,4488,-512,overworld; wait 2; chat passo-7; wait 1; cmd claim confirmar 1024,4488,2488,overworld; wait 2; cmd claim info; wait 2; chat passo-8; wait 1
; cmd tp Alice 5000.5 120 6000.5; wait 3; cmd claim criar 1025; wait 2; chat passo-9; wait 1; cmd claim criar 20; wait 2; chat passo-10; wait 1; quit"
c "op Alice"; c "gamemode creative Alice"; c "adjustclaimblocks Alice 2000000"
for _ in $(seq 120); do grep -q "passo-10" "$W/Alice.log" && break; sleep 1; done

trecho() { sed -n "/passo-$1\$/,/passo-$2\$/p" "$W/Alice.log"; }
diz() { trecho "$1" "$2" | grep -q -- "$3"; }       # diz <de> <ate> <texto>
confere "o roteiro foi ate o fim" grep -q "passo-10" "$W/Alice.log"
botao() { grep -v "^SENT" "$W/Alice.log" | grep -qE -- "$1"; }   # o comando que a mensagem traz no botao
confere "apagar: o botao leva o terreno da pergunta" botao "/claim apagar confirmar 1\b"
confere "apagar: em outro terreno, o botao nao apaga nada" nao diz 1 2 "Terreno removido"
confere "apagar: e explica o motivo" diz 1 2 "Nada foi apagado"
confere "apagar: depois de cancelar, o botao nao apaga" nao diz 2 3 "Terreno removido"
confere "apagar: no terreno mostrado, o botao apaga" diz 3 4 "Terreno removido"
confere "apagar: sobrou so o outro terreno" bash -c '[ "$(grep -c "12 *x *12" <<<"$1")" -ge 1 ] && ! grep -q "11 *x *11" <<<"$1"' _ "$(trecho 4 5)"
confere "previa: cada botao leva a sua previa" eval 'botao "/claim confirmar 1024,4488,-512,overworld" && botao "/claim confirmar 1024,4488,2488,overworld"'
confere "previa: o botao da antiga nao cria nada" nao diz 6 7 "Terreno criado"
confere "previa: e avisa que ela e antiga" diz 6 7 "previa antiga"
confere "previa: o botao da nova cria" diz 7 8 "Terreno criado"
confere "previa: no lugar certo" diz 7 8 "4488, 2488"
confere "tamanho: 1025 nao cria nem cobra" nao diz 8 9 "Terreno criado"
confere "tamanho: e diz qual e o maximo" diz 8 9 "1.024"
confere "tamanho: dentro do limite continua criando" diz 9 10 "20 x 20"
fim

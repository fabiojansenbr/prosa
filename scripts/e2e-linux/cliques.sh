# Cliques nas bordas e ao lado da cápsula têm de chegar à janela de baixo, em ditados seguidos.
# Roda dentro da sessão de `sessao.sh`, depois de `teste.py` ter criado o perfil.
set -a; . /work/ambiente; set +a; cd /work; C=/target/release/prosa-cli; unset WEBKIT_DISABLE_DMABUF_RENDERER
swaymsg -q 'workspace 9; gaps inner all set 0; gaps outer all set 0'; pkill -x foot; sleep .3
foot --title esquerda sh -c 'sleep 9999' 2>/dev/null & sleep .6; foot --title direita sh -c 'sleep 9999' 2>/dev/null & sleep .6
foco(){ swaymsg -t get_tree -r | python3 -c "
import json,sys
def f(n):
    if n.get('focused'): print(n.get('name'))
    for c in n.get('nodes',[])+n.get('floating_nodes',[]): f(c)
f(json.load(sys.stdin))"; }
sleep 1.5
testa(){ # nome x y: põe o foco do outro lado e clica
  alvo=esquerda; outro=direita; [ $2 -gt 640 ] && { alvo=direita; outro=esquerda; }
  swaymsg -q "[title=\"$outro\"] focus"; sleep .15; ./clique $2 $3; sleep .25
  [ "$(foco)" = $alvo ] && echo "  ok    $1" || echo "  FALHA $1 (foco: $(foco))"; }
for ind in glow pill; do
  $C quit; pkill -x prosa; sleep 1
  python3 -c "
import json;p='/work/perfil/config.json';c=json.load(open(p));c['indicator']='$ind';json.dump(c,open(p,'w'))"
  nohup /target/release/prosa >/tmp/p.log 2>&1 & sleep 7
  for n in 1 2 3; do echo "$ind, ditado $n"; $C start ditar; sleep .9
    if [ $ind = glow ]; then testa esquerda 6 400; testa direita 1274 400; testa cima 300 28; testa baixo 900 792
    else testa "ao lado, à esquerda" 250 768; testa "ao lado, à direita" 1030 768; fi
    $C cancel; sleep .9; done
done

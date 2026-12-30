### Português (919 falas)

| Motor | Erro por palavra, % [95%] | Sem algarismos, % | Erro por letra, % | Diferença para o tinyasr, pontos | Falas sem texto | Escreveu algarismo | × tempo real | Aparelho | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr (4 threads) | 6,9 [6,4 a 7,6] | 6,2 | 2,6 | +0,0 [+0,0 a +0,0] | 0 | 184/187 | 154 | cpu | 307 |
| tinyasr (feixe 1) | 7,2 [6,6 a 7,8] | 6,4 | 2,6 | +0,2 [-0,0 a +0,4] | 0 | 182/187 | 78 | cpu | 235 |
| tinyasr | 6,9 [6,4 a 7,6] | 6,2 | 2,6 |  | 0 | 184/187 | 71 | cpu | 226 |
| Whisper base | 14,1 [13,4 a 14,9] | 13,4 | 5,0 | +7,2 [+6,6 a +7,7] | 0 | 182/187 | 57 | metal:Apple M2 | 283 |
| Whisper small | 7,9 [7,3 a 8,6] | 7,2 | 2,9 | +1,0 [+0,6 a +1,4] | 0 | 176/187 | 26 | metal:Apple M2 | 572 |
| Whisper turbo | 4,2 [3,8 a 4,7] | 3,9 | 1,7 | -2,7 [-3,1 a -2,3] | 0 | 186/187 | 12 | metal:Apple M2 | 1186 |

### Inglês (300 falas)

| Motor | Erro por palavra, % [95%] | Sem algarismos, % | Erro por letra, % | Diferença para o tinyasr, pontos | Falas sem texto | Escreveu algarismo | × tempo real | Aparelho | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | 9,5 [8,4 a 10,5] | 8,0 | 4,3 |  | 0 | 43/63 | 75 | cpu | 242 |
| Whisper base | 9,9 [8,9 a 11,1] | 8,9 | 4,3 | +0,4 [-0,6 a +1,5] | 0 | 63/63 | 68 | metal:Apple M2 | 272 |
| Whisper small | 6,8 [6,0 a 7,6] | 5,9 | 2,8 | -2,7 [-3,5 a -2,0] | 0 | 62/63 | 32 | metal:Apple M2 | 559 |
| Whisper turbo | 5,4 [4,7 a 6,2] | 4,8 | 2,4 | -4,1 [-4,9 a -3,2] | 0 | 62/63 | 14 | metal:Apple M2 | 1175 |

### Espanhol (300 falas)

| Motor | Erro por palavra, % [95%] | Sem algarismos, % | Erro por letra, % | Diferença para o tinyasr, pontos | Falas sem texto | Escreveu algarismo | × tempo real | Aparelho | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | 6,0 [5,3 a 6,9] | 5,4 | 2,2 |  | 0 | 56/57 | 77 | cpu | 224 |
| Whisper base | 12,2 [11,1 a 13,3] | 11,7 | 3,8 | +6,2 [+5,3 a +7,1] | 0 | 57/57 | 56 | metal:Apple M2 | 264 |
| Whisper small | 6,6 [5,9 a 7,5] | 6,1 | 2,1 | +0,6 [-0,0 a +1,2] | 0 | 56/57 | 26 | metal:Apple M2 | 555 |
| Whisper turbo | 3,8 [3,2 a 4,5] | 3,2 | 1,4 | -2,2 [-2,8 a -1,7] | 0 | 56/57 | 13 | metal:Apple M2 | 1172 |

### Português com ruído a 15 dB (200 falas)

| Motor | Erro por palavra, % [95%] | Sem algarismos, % | Erro por letra, % | Diferença para o tinyasr, pontos | Falas sem texto | Escreveu algarismo | × tempo real | Aparelho | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | 8,8 [7,4 a 10,2] | 8,3 | 3,3 |  | 0 | 39/41 | 73 | cpu | 236 |
| Whisper base | 20,7 [18,4 a 23,3] | 19,7 | 8,2 | +11,9 [+10,1 a +13,9] | 0 | 39/41 | 55 | metal:Apple M2 | 274 |
| Whisper small | 10,7 [9,1 a 12,5] | 9,6 | 4,3 | +1,9 [+0,8 a +3,2] | 0 | 38/41 | 26 | metal:Apple M2 | 566 |
| Whisper turbo | 4,7 [3,8 a 5,7] | 4,5 | 1,8 | -4,0 [-5,0 a -3,2] | 0 | 40/41 | 12 | metal:Apple M2 | 1176 |

### Common Voice e falas do projeto (24 falas, 165 palavras)

| Motor | Erro por palavra, % [95%] | Sem algarismos, % | Erro por letra, % | Diferença para o tinyasr, pontos | Falas sem texto | Escreveu algarismo | × tempo real | Aparelho | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | 14,5 [7,0 a 23,2] | 14,5 | 5,8 |  | 1 | 0/0 | 87 | cpu | 104 |
| Whisper base | 40,0 [24,2 a 57,7] | 40,0 | 17,1 | +25,5 [+12,2 a +40,5] | 2 | 0/0 | 87 | metal:Apple M2 | 236 |
| Whisper small | 25,5 [13,5 a 38,7] | 25,5 | 10,5 | +10,9 [+2,3 a +20,1] | 1 | 0/0 | 38 | metal:Apple M2 | 531 |
| Whisper turbo | 18,2 [8,3 a 29,4] | 18,2 | 9,7 | +3,6 [-5,0 a +14,7] | 2 | 0/0 | 14 | metal:Apple M2 | 1128 |

### Só processador, 60 falas em português

| Motor | Threads | × tempo real | CPU por segundo de áudio, % de um núcleo | Abrir, ms | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: |
| tinyasr (4 threads) | 4 | 150 | 2,3 | 99 | 260 |
| tinyasr | 1 | 70 | 1,4 | 363 | 222 |
| Whisper base | auto | 45 | 8,0 | 386 | 388 |
| Whisper small | auto | 14 | 26,6 | 1098 | 745 |
| Whisper turbo | auto | 4 | 93,5 | 5109 | 1468 |

### Ditado em tempo real, 40 falas curtas em português

| Motor | Aparelho | Fim da fala ao texto, mediana ms | p95 ms | Pior ms | Primeiro texto na tela, mediana s | Falas com parcial | CPU, % de um núcleo | Erro por palavra, % | Pico de memória, MB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr | cpu | 173 | 337 | 347 | 1,13 | 40/40 | 31 | 5,4 | 200 |
| Whisper base | metal:Apple M2 | 78 | 140 | 147 | 1,47 | 40/40 | 10 | 14,0 | 254 |
| Whisper small (CPU) | cpu | 245 | 372 | 380 | 1,81 | 40/40 | 171 | 7,8 | 730 |
| Whisper small | metal:Apple M2 | 138 | 232 | 247 | 1,52 | 40/40 | 12 | 7,6 | 557 |
| Whisper turbo | metal:Apple M2 | 340 | 418 | 775 | 1,65 | 40/40 | 8 | 2,5 | 1166 |

### Ao vivo, 29 falas em 363 s de áudio contínuo

Os três atrasos são mediana / percentil 90 / pior, em segundos.

| Motor | Aparelho | Do começo da fala ao primeiro texto | Até 3 s | Do fim da fala à fala inteira na tela | Do fim da fala ao texto definitivo | Atualizações por minuto | CPU, % de um núcleo | Pico de memória, MB | Erro por palavra, % |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr (econômico) | cpu | 0,9 / 1,1 / 2,0 | 29/29 | 0,4 / 0,8 / 0,8 | 0,8 / 0,9 / 3,3 | 73 | 18 | 253 | 8,4 |
| tinyasr | cpu | 0,9 / 1,2 / 2,3 | 29/29 | 0,1 / 0,8 / 0,9 | 0,7 / 0,9 / 3,3 | 115 | 30 | 350 | 8,3 |
| Whisper base (CPU) | cpu | 1,9 / 2,1 / 3,9 | 28/29 | 0,5 / 1,2 / 1,3 | 0,8 / 1,3 / 1,4 | 20 | 19 | 284 | 20,3 |
| Whisper base | metal:Apple M2 | 1,9 / 2,1 / 3,9 | 28/29 | 0,5 / 1,2 / 1,3 | 0,8 / 1,3 / 1,4 | 20 | 4 | 248 | 20,5 |
| Whisper small (CPU) | cpu | 2,0 / 2,3 / 3,9 | 28/29 | 0,6 / 1,4 / 1,4 | 1,0 / 1,4 / 1,5 | 20 | 50 | 579 | 11,7 |
| Whisper small (prévia de 0,9 s) | metal:Apple M2 | 0,9 / 1,1 / 2,7 | 29/29 | 0,2 / 0,5 / 0,5 | 0,9 / 1,3 / 1,4 | 47 | 8 | 549 | 11,4 |
| Whisper small (janela de reunião) | metal:Apple M2 | 1,9 / 2,2 / 3,8 | 28/29 | 0,9 / 1,1 / 1,3 | 1,1 / 1,4 / 1,7 | 20 | 4 | 553 | 9,4 |
| Whisper small | metal:Apple M2 | 1,9 / 2,2 / 3,8 | 28/29 | 0,6 / 1,3 / 1,4 | 0,9 / 1,4 / 1,4 | 20 | 5 | 544 | 11,4 |
| Whisper turbo (janela de reunião) | metal:Apple M2 | 2,1 / 10,4 / 12,8 | 21/29 | 1,2 / 2,1 / 2,3 | 1,5 / 2,3 / 2,4 | 15 | 3 | 1175 | 5,5 |
| Whisper turbo | metal:Apple M2 | 2,1 / 2,3 / 4,0 | 28/29 | 0,7 / 1,3 / 1,5 | 1,1 / 1,5 / 1,6 | 21 | 4 | 1157 | 5,5 |

### Áudio sem fala, 30 s cada, pelo caminho ao vivo

| Áudio | Motor | Palavras definitivas | Máximo de palavras na tela | Texto | CPU, % de um núcleo |
| --- | ---: | ---: | ---: | ---: | ---: |
| avisos | tinyasr | 0 | 0 | — | 9 |
| avisos | Whisper base | 0 | 0 | — | 3 |
| avisos | Whisper turbo | 0 | 0 | — | 2 |
| avisos | Whisper small | 0 | 0 | — | 3 |
| ruido | tinyasr | 0 | 0 | — | 5 |
| ruido | Whisper base | 0 | 0 | — | 1 |
| ruido | Whisper turbo | 0 | 0 | — | 1 |
| ruido | Whisper small | 0 | 0 | — | 1 |
| silencio | tinyasr | 0 | 0 | — | 5 |
| silencio | Whisper base | 0 | 0 | — | 1 |
| silencio | Whisper turbo | 0 | 0 | — | 1 |
| silencio | Whisper small | 0 | 0 | — | 1 |

### Sessão longa do tinyasr, o mesmo áudio de 6 min dez vezes seguidas

| Rodada | Minutos de áudio | Sessões ao mesmo tempo | Memória ao fim de cada volta, MB | Pico, MB | Palavras por volta | × tempo real por sessão |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| tinyasr (2 pistas) | 61 | 2 | 193 171 152 161 167 153 155 143 157 165 | 478 | 596 a 602 | 2,6 |
| tinyasr | 61 | 1 | 155 254 219 175 125 179 182 143 167 159 | 352 | 596 a 602 | 3,7 |

### Detecção de idioma do tinylid entre pt, en e es

| Áudio ouvido | Português | Inglês | Espanhol | Tempo mediano, ms |
| --- | ---: | ---: | ---: | ---: |
| 3 s | 876/919 | 299/300 | 289/300 | 12 |
| 5 s | 912/919 | 300/300 | 300/300 | 22 |
| 10 s | 918/919 | 300/300 | 300/300 | 48 |

### Dicionário: 28 falas sintéticas com os dez termos sugeridos

| Motor | Nomes certos | Termos técnicos certos | Falas com termo intruso | Erro por palavra, % |
| --- | ---: | ---: | ---: | ---: |
| tinyasr com dicionário | 8/12 | 2/8 | 0 | 28,3 |
| tinyasr com dicionário, reforço 3 | 8/12 | 2/8 | 0 | 28,3 |
| tinyasr com dicionário, reforço 6 | 6/12 | 2/8 | 3 | 29,3 |
| tinyasr sem dicionário | 8/12 | 2/8 | 0 | 28,3 |
| Whisper small com dicionário | 11/12 | 5/8 | 0 | 22,8 |
| Whisper small sem dicionário | 10/12 | 2/8 | 0 | 29,3 |
| Whisper turbo com dicionário | 11/12 | 5/8 | 0 | 18,5 |
| Whisper turbo sem dicionário | 8/12 | 3/8 | 0 | 26,1 |


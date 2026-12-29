"""Desenha o gráfico do estudo a partir do resumo.json que pontuar.py escreve.

    python3 grafico.py resumo.json grafico.svg [grafico.html]

Quatro painéis de barras, um por medida, com o tinyasr em destaque e os modelos Whisper em cinza.
O SVG serve ao relatório; o HTML mostra o mesmo desenho em tema claro ou escuro, com os números
também em tabela.
"""
from pathlib import Path
import json
import sys

MOTORS = [("tinyasr", "tinyasr"), ("whisper-base-q8_0", "Whisper base"),
          ("whisper-small-q8_0", "Whisper small"), ("whisper-large-v3-turbo-q8_0", "Whisper turbo")]
SIZES = {"tinyasr": 32.2, "whisper-base-q8_0": 81.8, "whisper-small-q8_0": 264.5, "whisper-large-v3-turbo-q8_0": 874.2}
LIGHT = {"surface": "#ffffff", "text": "#191919", "muted": "#666666", "grid": "#e3e3e3", "accent": "#257de0", "rest": "#b4b4b4"}
DARK = {"surface": "#191919", "text": "#efefef", "muted": "#9c9c9c", "grid": "#3a3a3a", "accent": "#338ced", "rest": "#6f6f6f"}


def number(value, digits):
    return f"{value:.{digits}f}".replace(".", ",")


def panels(summary):
    pt = summary["precisao"]["pt"]
    live = summary["aovivo"]
    cpu = summary["cpu"]
    return [
        ("Erro por palavra em português", "919 falas do FLEURS · %", 1,
         [pt[m]["erro_por_palavra"] for m, _ in MOTORS]),
        ("Ao vivo: do começo da fala ao primeiro texto", "mediana em 29 falas · segundos", 1,
         [live[m]["primeiro_texto_s"][0] for m, _ in MOTORS]),
        ("Processador sem placa de vídeo", "por segundo de áudio · % de um núcleo", 1,
         [100 * cpu[m]["cpu_s"] / cpu[m]["audio_s"] for m, _ in MOTORS]),
        ("Tamanho do modelo", "arquivo a baixar · MB", 0, [SIZES[m] for m, _ in MOTORS]),
    ]


def svg(summary, colors, standalone=True):
    width, panel_w, panel_h, left, bar_h, gap = 960, 480, 170, 118, 20, 10
    data = panels(summary)
    height = 2 * panel_h + 8
    font = "font-family=\"-apple-system, 'Segoe UI', Helvetica, Arial, sans-serif\""
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}" '
           f'role="img" aria-label="Comparação entre o tinyasr e três modelos Whisper em quatro medidas" {font}>']
    if standalone:
        out.append(f'<rect width="{width}" height="{height}" fill="{colors["surface"]}"/>')
    for index, (title, unit, digits, values) in enumerate(data):
        x0, y0 = (index % 2) * panel_w, (index // 2) * panel_h
        scale = (panel_w - left - 86) / max(values)
        out.append(f'<text x="{x0 + 16}" y="{y0 + 26}" font-size="14" font-weight="600" fill="{colors["text"]}">{title}</text>')
        out.append(f'<text x="{x0 + 16}" y="{y0 + 44}" font-size="12" fill="{colors["muted"]}">{unit}</text>')
        out.append(f'<line x1="{x0 + left}" y1="{y0 + 54}" x2="{x0 + left}" y2="{y0 + 54 + 4 * (bar_h + gap) - gap + 4}" stroke="{colors["grid"]}"/>')
        for row, ((_, name), value) in enumerate(zip(MOTORS, values)):
            y = y0 + 58 + row * (bar_h + gap)
            fill = colors["accent"] if row == 0 else colors["rest"]
            length = max(2, value * scale)
            weight = "600" if row == 0 else "400"
            out.append(f'<text x="{x0 + left - 8}" y="{y + 14}" font-size="12" text-anchor="end" font-weight="{weight}" fill="{colors["text"]}">{name}</text>')
            out.append(f'<path d="M{x0 + left},{y} h{length - 4:.1f} a4,4 0 0 1 4,4 v{bar_h - 8} a4,4 0 0 1 -4,4 h-{length - 4:.1f} z" fill="{fill}">'
                       f'<title>{name}: {number(value, digits)}</title></path>')
            out.append(f'<text x="{x0 + left + length + 6:.1f}" y="{y + 14}" font-size="12" font-weight="{weight}" fill="{colors["text"]}">{number(value, digits)}</text>')
    out.append("</svg>")
    return "\n".join(out)


def html(summary):
    rows = "".join(
        "<tr><th scope='row'>" + name + "</th>" + "".join(f"<td>{number(values[i], digits)}</td>" for _, _, digits, values in panels(summary)) + "</tr>"
        for i, (_, name) in enumerate(MOTORS))
    heads = "".join(f"<th scope='col'>{title}<br><small>{unit}</small></th>" for title, unit, _, _ in panels(summary))
    return f"""<!DOCTYPE html>
<html lang="pt-BR"><head><meta charset="utf-8"><title>tinyasr e Whisper no Prosa</title>
<style>
body {{ margin: 0; padding: 20px; background: #fff; color: #191919; font: 14px -apple-system, 'Segoe UI', Helvetica, Arial, sans-serif; }}
.dark {{ display: none; }}
h1 {{ font-size: 18px; margin: 0 0 4px; }} p {{ margin: 0 0 12px; color: #666; }}
svg {{ max-width: 100%; height: auto; }}
table {{ border-collapse: collapse; margin-top: 16px; }} th, td {{ padding: 6px 12px; text-align: right; border-bottom: 1px solid #e3e3e3; font-weight: 400; }}
th[scope=row] {{ text-align: left; font-weight: 600; }} small {{ color: #666; }}
@media (prefers-color-scheme: dark) {{
  body {{ background: #191919; color: #efefef; }} p, small {{ color: #9c9c9c; }}
  .light {{ display: none; }} .dark {{ display: block; }} th, td {{ border-color: #3a3a3a; }}
}}
</style></head><body>
<h1>O tinyasr contra os modelos Whisper do Prosa</h1>
<p>Apple M2, mesmo áudio para todos. Em todas as medidas, menos é melhor.</p>
<div class="light">{svg(summary, LIGHT, False)}</div>
<div class="dark">{svg(summary, DARK, False)}</div>
<table><thead><tr><th></th>{heads}</tr></thead><tbody>{rows}</tbody></table>
</body></html>
"""


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    summary = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    Path(sys.argv[2]).write_text(svg(summary, LIGHT) + "\n", encoding="utf-8")
    if len(sys.argv) > 3:
        Path(sys.argv[3]).write_text(html(summary), encoding="utf-8")

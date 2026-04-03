// GetNote 极简模板
// 无装饰，适合纯文字阅读

#let note(
  title: "",
  date: "",
  tags: (),
  note-type: "",
  images: (),
  body,
) = {
  set page(margin: (x: 3cm, y: 3cm))
  set text(font: ("LXGW WenKai", "Noto Color Emoji"), size: 11pt)
  set par(leading: 0.85em, first-line-indent: 0em, spacing: 1em)

  set list(indent: 1em, body-indent: 0.5em, spacing: 0.6em)
  set enum(indent: 1em, body-indent: 0.5em, spacing: 0.6em)

  show raw.where(block: true): it => {
    block(
      width: 100%,
      fill: rgb("f8f8f8"),
      inset: (x: 10pt, y: 8pt),
      above: 0.8em,
      below: 0.8em,
    )[#text(font: "DejaVu Sans Mono", size: 9pt)[#it]]
  }

  // ── 标题 ──
  text(size: 18pt, weight: "bold")[#title]
  v(0.3em)
  text(size: 9pt, fill: rgb("aaaaaa"))[#date]
  v(1.5em)

  // ── 图片 ──
  if images.len() > 0 {
    for img in images {
      align(center)[
        #image(img, width: 90%, height: 40%)
      ]
      v(0.5em)
    }
    v(1em)
  }

  // ── 正文 ──
  body
}

// GetNote 手机模板
// 窄幅、大字、淡橙色系、纸质纹理

// 纸张纹理：用细密斜线模拟纤维感
#let paper-texture = pattern(size: (6pt, 6pt))[
  #place(line(start: (0pt, 6pt), end: (6pt, 0pt), stroke: 0.2pt + rgb("e8ddd0")))
]

// 卡片纸纹理：细点阵
#let card-texture = pattern(size: (4pt, 4pt))[
  #place(circle(radius: 0.25pt, fill: rgb("e0d6c8")))
]

#let note(
  title: "",
  date: "",
  tags: (),
  note-type: "",
  images: (),
  body,
) = {
  set page(
    width: 390pt,
    height: auto,
    margin: (x: 16pt, y: 20pt),
    fill: rgb("fdf8f4"),
    background: place(top + left, rect(width: 100%, height: 100%, fill: paper-texture)),
  )
  set text(font: ("LXGW WenKai", "Noto Color Emoji"), size: 10.5pt, fill: rgb("3d3027"))
  set par(leading: 1em, first-line-indent: 0em, spacing: 1.4em)
  set block(spacing: 1.4em)
  show math.equation.where(block: true): set block(above: 1.2em, below: 1.2em)

  // ── 标题样式 ──
  show heading.where(level: 1): it => {
    block(above: 1.8em, below: 0.8em)[
      #block(
        width: 100%,
        fill: rgb("f4a261"),
        radius: 10pt,
        inset: (x: 14pt, y: 10pt),
      )[#text(size: 14pt, weight: "bold", fill: white)[#it.body]]
    ]
  }

  show heading.where(level: 2): it => {
    block(above: 1.4em, below: 0.5em)[
      #box(fill: rgb("e76f51"), radius: 3pt, inset: 3pt)[
        #text(size: 3pt, fill: rgb("e76f51"))[.]
      ]
      #h(5pt)
      #text(size: 12pt, weight: "bold", fill: rgb("3d3027"))[#it.body]
    ]
  }

  show heading.where(level: 3): it => {
    v(0.4em)
    block(
      width: 100%,
      fill: gradient.linear(rgb("f4a261"), rgb("e9c46a"), angle: 135deg),
      radius: 8pt,
      inset: (x: 12pt, y: 8pt),
      above: 1em,
      below: 0.6em,
    )[#text(size: 11pt, weight: "bold", fill: rgb("3d2000"))[#it.body]]
  }

  show heading.where(level: 4): it => {
    block(above: 0.8em, below: 0.4em)[
      #box(
        fill: rgb("fde8cd"),
        radius: 4pt,
        inset: (x: 7pt, y: 3pt),
      )[#text(size: 10pt, weight: "bold", fill: rgb("8a5a20"))[#it.body]]
    ]
  }

  // ── 代码块 ──
  show raw.where(block: true): it => {
    block(
      width: 100%,
      fill: rgb("fef0e0"),
      radius: 8pt,
      inset: (x: 12pt, y: 10pt),
      above: 0.8em,
      below: 0.8em,
    )[#text(font: "DejaVu Sans Mono", size: 8pt, fill: rgb("5a3e1b"))[#it]]
  }

  show raw.where(block: false): it => {
    box(
      fill: rgb("fde8cd"),
      outset: (x: 2pt, y: 2.5pt),
      radius: 3pt,
    )[#text(font: "DejaVu Sans Mono", size: 8.5pt, fill: rgb("c2255c"))[#it]]
  }

  // ── 引用块 ──
  show quote: it => {
    block(
      width: 100%,
      fill: rgb("fef6ee"),
      stroke: (left: 3pt + rgb("e9c46a")),
      radius: (right: 6pt),
      inset: (x: 12pt, y: 8pt),
      above: 0.8em,
      below: 0.8em,
    )[#text(fill: rgb("5a4a3a"))[#it.body]]
  }

  // ── 列表 ──
  set list(indent: 0.5em, body-indent: 0.4em, spacing: 1.4em, marker: text(fill: rgb("e76f51"))[•])
  set enum(indent: 0.5em, body-indent: 0.4em, spacing: 1.4em)

  // ━━━━ 封面卡片 ━━━━
  block(
    width: 100%,
    fill: gradient.linear(rgb("fcc89b"), rgb("f8deb5"), angle: 135deg),
    radius: 12pt,
    inset: (x: 18pt, y: 16pt),
    stroke: 0.5pt + rgb("e8d5c0"),
  )[
    #align(center)[
      #text(size: 17pt, weight: "bold", fill: rgb("3d2000"))[#title]
      #v(0.4em)
      #text(size: 8.5pt, fill: rgb("7a5530"))[#date]
      #if tags.len() > 0 {
        v(0.4em)
        for tag in tags {
          box(
            fill: rgb("ffffff").transparentize(40%),
            inset: (x: 6pt, y: 3pt),
            radius: 10pt,
          )[#text(size: 7pt, fill: rgb("5a3800"))[#tag]]
          h(3pt)
        }
      }
    ]
  ]
  v(0.8em)

  // ━━━━ 图片卡片 ━━━━
  if images.len() > 0 {
    block(
      width: 100%,
      fill: white,
      radius: 10pt,
      inset: (x: 10pt, y: 10pt),
      stroke: 0.5pt + rgb("e8d5c0"),
    )[
      #for img in images {
        block(
          clip: true,
          radius: 8pt,
          width: 100%,
          above: 4pt,
          below: 4pt,
        )[#image(img, width: 100%)]
      }
    ]
    v(0.6em)
  }

  // ━━━━ 正文卡片（带点阵纹理） ━━━━
  block(
    width: 100%,
    fill: card-texture,
    radius: 10pt,
    inset: 0pt,
    stroke: 0.5pt + rgb("e8d5c0"),
  )[
    #block(
      width: 100%,
      fill: rgb("ffffff").transparentize(10%),
      radius: 10pt,
      inset: (x: 14pt, y: 14pt),
    )[#body]
  ]
}

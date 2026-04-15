// GetNote 默认模板
// 模板函数接收笔记数据，返回排版后的文档

#let note(
  title: "",
  date: "",
  tags: (),
  note-type: "",
  images: (),
  body,
) = {
  set page(margin: (x: 2.2cm, y: 2cm), footer: context {
    let current = counter(page).get().first()
    let total = counter(page).final().first()
    if total > 1 {
      align(center)[#text(size: 7.5pt, fill: rgb("bbbbbb"))[#current / #total]]
    }
  })
  set text(font: ("LXGW WenKai", "Noto Color Emoji"), size: 10pt, fill: rgb("2c2c2c"))
  set par(leading: 1em, first-line-indent: 0em, spacing: 1.4em)
  set block(spacing: 1.4em)
  show math.equation.where(block: true): set block(above: 1.2em, below: 1.2em)

  // ── 标题样式 ──
  show heading.where(level: 1): it => {
    block(above: 2em, below: 0.8em)[
      #text(size: 16pt, weight: "bold", fill: rgb("1a1a1a"))[#it.body]
      #v(0.4em)
      #line(length: 100%, stroke: 0.6pt + rgb("d0d0d0"))
    ]
  }

  show heading.where(level: 2): it => {
    block(above: 1.6em, below: 0.6em)[
      #text(size: 13pt, weight: "bold", fill: rgb("1a1a1a"))[#it.body]
    ]
  }

  show heading.where(level: 3): it => {
    v(0.8em)
    block(
      width: 100%,
      stroke: (bottom: 1.2pt + rgb("e5e5e5")),
      inset: (bottom: 8pt),
      above: 1.2em,
      below: 0.6em,
    )[
      #text(size: 12.5pt, weight: "bold", fill: rgb("1a1a1a"))[#it.body]
    ]
  }

  show heading.where(level: 4): it => {
    block(above: 1em, below: 0.4em)[
      #text(size: 10.5pt, weight: "bold", fill: rgb("444444"))[#it.body]
    ]
  }

  // ── 代码块 ──
  show raw.where(block: true): it => {
    block(
      width: 100%,
      fill: rgb("f5f5f5"),
      radius: 4pt,
      inset: (x: 12pt, y: 10pt),
      above: 0.8em,
      below: 0.8em,
    )[#text(font: "DejaVu Sans Mono", size: 8.5pt)[#it]]
  }

  show raw.where(block: false): it => {
    box(
      fill: rgb("f0f0f0"),
      outset: (x: 2pt, y: 2.5pt),
      radius: 2pt,
    )[#text(font: "DejaVu Sans Mono", size: 8.5pt)[#it]]
  }

  // ── 引用块 ──
  show quote: it => {
    block(
      width: 100%,
      inset: (left: 14pt, y: 6pt, right: 6pt),
      above: 0.8em,
      below: 0.8em,
    )[
      #place(left, dx: -14pt)[#line(length: 100%, angle: 90deg, stroke: 2.5pt + rgb("d0d0d0"))]
      #text(fill: rgb("666666"))[#it.body]
    ]
  }

  // ── 列表 ──
  set list(indent: 0.6em, body-indent: 0.4em, spacing: 1.4em)
  set enum(indent: 0.6em, body-indent: 0.4em, spacing: 1.4em)

  // ── 封面 ──
  align(center)[
    #v(1.5em)
    #text(size: 22pt, weight: "bold", fill: rgb("1a1a1a"))[#title]
    #v(0.8em)
    #text(size: 9pt, fill: rgb("999999"))[#date]
    #if tags.len() > 0 {
      v(0.5em)
      for tag in tags {
        box(stroke: 0.5pt + rgb("cccccc"), inset: (x: 6pt, y: 3pt), radius: 10pt)[
          #text(size: 7.5pt, fill: rgb("777777"))[#tag]
        ]
        h(4pt)
      }
    }
    #v(2em)
  ]

  // ── 图片 ──
  if images.len() > 0 {
    for img in images {
      align(center)[
        #block(
          clip: true,
          radius: 6pt,
          stroke: 0.5pt + rgb("e0e0e0"),
          above: 0.8em,
          below: 0.8em,
        )[#image(img, width: 100%, height: 40%)]
      ]
    }
    v(0.5em)
  }

  // ── 正文 ──
  body
}

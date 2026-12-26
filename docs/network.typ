// Made with typst compile --root .. --input theme=light network.typ network-light.svg.
#import "@preview/cetz:0.5.3"

#let dark = sys.inputs.at("theme", default: "light") == "dark"
#let ink = rgb(if dark { "#efefef" } else { "#191919" })
#let soft = rgb(if dark { "#9c9c9c" } else { "#666666" })
#let line-color = rgb(if dark { "#4a525c" } else { "#c4cbd3" })
#let paper = rgb(if dark { "#0d1117" } else { "#ffffff" })
#let accent = rgb(if dark { "#338ced" } else { "#257de0" })
#let tint = rgb(if dark { "#12304f" } else { "#dbeafe" })
#let squares = if dark { (rgb("#8b98a8"), rgb("#4d5f75")) } else { (rgb("#eef1f5"), rgb("#a9bacd")) }

#set page(width: auto, height: auto, margin: 4pt, fill: none)
#set text(font: "Inter", size: 10pt, fill: ink)

// After 1. e4 e5 2. Nf3 Nc6.
#let position = ("r.bqkbnr", "pppp.ppp", "..n.....", "....p...", "....P...", ".....N..", "PPPP.PPP", "RNBQKB.R")

#cetz.canvas(length: 1cm, {
  import cetz.draw: *

  let neuron(x, y, on: false, r: 0.15) = circle(
    (x, y), radius: r, fill: if on { accent } else { paper }, stroke: 0.8pt + if on { accent } else { soft },
  )
  let dots(x, y) = for d in (-0.13, 0, 0.13) { circle((x, y + d), radius: 0.025, fill: soft, stroke: none) }
  let connect(x1, ys1, x2, ys2) = for a in ys1 { for b in ys2 { line((x1, a), (x2, b), stroke: 0.35pt + line-color) } }
  let caption(x, title, note) = {
    content((x, -4.1), text(weight: 600, top-edge: "cap-height", bottom-edge: "baseline", title))
    content((x, -4.6), text(size: 9pt, fill: soft, top-edge: "cap-height", bottom-edge: "baseline", note))
  }

  let size = 0.62
  for (r, row) in position.enumerate() {
    for (f, piece) in row.clusters().enumerate() {
      let (x, y) = (f * size, (3 - r) * size)
      rect((x, y), (x + size, y + size), fill: squares.at(calc.rem(r + f, 2)), stroke: none)
      if piece != "." {
        let file = (if piece == upper(piece) { "w" } else { "b" }) + upper(piece)
        content((x + size / 2, y + size / 2), image("../web/pieces/" + file + ".svg", width: 0.56cm))
      }
    }
  }
  caption(4 * size, [Position], [White to move])

  let lanes = (
    (2.15, [White's view], (("own knight on f3", true), ("own knight on g1", false), ("enemy pawn on e5", true))),
    (-2.15, [Black's view], (("own knight on c6", true), ("own knight on b8", false), ("enemy pawn on e4", true))),
  )
  let (inputs, first, second, third, out) = (9.6, 12.4, 15.2, 17.6, 19.8)
  let ys2 = (1.25, 0.75, 0.25, -0.25, -1.25)
  let ys3 = (1.75, 1.25, 0.75, 0.25, -0.25, -0.75, -1.75)
  let hidden = (0.95, 0.5, 0.05, -0.95)

  for (lane, title, rows) in lanes {
    let ins = rows.enumerate().map(((i, _)) => lane + 0.75 - 0.5 * i)
    connect(inputs, ins, first, hidden.map(y => y + lane))
    connect(first, hidden.map(y => y + lane), second, ys2)
  }
  connect(second, ys2, third, ys3)
  connect(third, ys3, out, (0,))

  for (lane, title, rows) in lanes {
    let side = if lane > 0 { 1 } else { -1 }
    bezier((8 * size + 0.15, side * 0.5), (6.1, lane), (5.6, side * 0.5), (5.5, lane), stroke: 1pt + soft, mark: (end: "stealth", fill: soft, scale: 0.8))
    content((inputs - 0.35, lane + 1.35), anchor: "east", text(weight: 600, title))
    for (i, (label, on)) in rows.enumerate() {
      let y = lane + 0.75 - 0.5 * i
      content((inputs - 0.35, y), anchor: "east", text(size: 9pt, fill: if on { ink } else { soft }, label))
      neuron(inputs, y, on: on)
    }
    dots(inputs, lane - 0.75)
    for y in hidden { circle((first, y + lane), radius: 0.15, fill: tint, stroke: 0.8pt + accent) }
    dots(first, lane - 0.45)
  }
  for y in ys2 { neuron(second, y) }
  dots(second, -0.75)
  for y in ys3 { neuron(third, y) }
  dots(third, -1.25)
  neuron(out, 0, on: true, r: 0.24)
  content((out + 0.45, 0), anchor: "west", text(size: 17pt, weight: 600, "+0.67"))

  caption(inputs - 1.2, [2 x 768 inputs], [filled if true])
  caption(first, [2 x 512 neurons], [updated after each move])
  caption(second, [16 neurons], [])
  caption(third, [32 neurons], [])
  caption(out + 0.75, [Score], [in pawns])
})

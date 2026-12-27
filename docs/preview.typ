// Made with typst compile --root .. --ppi 72 preview.typ preview.png, and then saved as web/preview.jpg.
#set page(width: 1280pt, height: 640pt, margin: 0pt, fill: rgb("#0d1117"))
#set text(font: "Inter", fill: rgb("#efefef"))

// Move 24 of https://lichess.org/1ty2dJFv.
#let position = ("r.....nr", ".bqNk..p", "p...Q...", ".p......", "...bPp..", ".....P.B", "PPP....P", "..K...R.")
#let last = ((1, 5), (4, 2))
#let size = 66pt

#place(dx: 56pt, dy: 56pt, box(width: 8 * size, height: 8 * size, radius: 6pt, clip: true, {
  for (y, row) in position.enumerate() {
    for (x, piece) in row.clusters().enumerate() {
      let dark = calc.odd(x + y)
      let fill = if (x, y) in last { if dark { "#5b98dc" } else { "#a9cdf6" } } else if dark { "#8aa0b8" } else { "#e6ebf1" }
      place(dx: x * size, dy: y * size, rect(width: size, height: size, fill: rgb(fill), stroke: none))
      if piece != "." {
        let file = (if piece == upper(piece) { "w" } else { "b" }) + upper(piece)
        place(dx: (x + 0.04) * size, dy: (y + 0.04) * size, image("../web/pieces/" + file + ".svg", width: 0.92 * size))
      }
    }
  }
}))

#place(dx: 640pt, dy: 62pt, text(size: 84pt, weight: 700, top-edge: "cap-height", "Sunsnake"))
#place(dx: 642pt, dy: 152pt, block(width: 580pt, text(size: 30pt, fill: rgb("#b4bcc6"))[A chess engine in Rust, \
  for desktops and microcontrollers]))
#place(dx: 640pt, dy: 260pt, box(width: 584pt, height: 324pt, radius: 6pt, clip: true, move(dy: -290pt, image("nucleo.jpg", width: 584pt, height: 642pt))))

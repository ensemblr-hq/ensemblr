//! The answers with tables both apps' snapshot scenes show (ADR 0135): the
//! owner's table with a sentence in its middle column, a table of figures,
//! and one with too many columns of figures for the reading column.

/// The question [`BOARDS`] answers.
pub const QUESTION: &str = "can you find solder practice boards";

/// The owner's case: a name, a sentence of what you practise, a rating and
/// a price. The sentence wraps inside the reading column; the rating and
/// the price stay on one line.
pub const BOARDS: &str = "**My pick is the \"DIY practice board soldering, SMD SMT\", the green \
board with 77 SMD parts, for €6.79.** It's a Best Seller with 4.4★ from 126 reviews, and arrives \
7–14 Nov.\n\n\
Two alternatives:\n\n\
| Option | What you practise | Rating | Price |\n\
| --- | --- | --- | --- |\n\
| **Rotating LED NE555 SMD kit** (2nd result) | SMD parts, and the LEDs spin when you get it \
right, so you know your joints are good | 4.1★ (403) | €6.99 |\n\
| **EMSea SMD/SMT exercise board** (scroll down) | SMD parts, built around NE555 and CD4017 \
chips | 4.7★ (10), 8 left | €11.09 |\n\n\
Skip the €19.99 kit that comes with a 100 W iron: you already have one.";

/// A table of short figures, which fits on one line and fills the column.
pub const FIGURES: &str = "How the three compare:\n\n\
| Board | Parts | Joints | Price | Arrives |\n\
| --- | ---: | ---: | ---: | --- |\n\
| DIY practice board | 77 | 154 | €6.79 | 7–14 Nov |\n\
| Rotating LED NE555 | 31 | 88 | €6.99 | 9–12 Nov |\n\
| EMSea exercise board | 45 | 102 | €11.09 | 8–10 Nov |";

/// Thirteen columns of prices that don't break: more than the reading
/// column holds even at their floors, so the table scrolls sideways.
pub const MONTHS: &str = "Their prices over the year:\n\n\
| Board | Jan | Feb | Mar | Apr | May | Jun | Jul | Aug | Sep | Oct | Nov | Dec |\n\
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n\
| DIY practice board | €7.49 | €7.49 | €7.19 | €7.19 | €6.99 | €6.99 | €6.99 | €6.89 | €6.89 | €6.79 | €6.79 | €6.79 |\n\
| Rotating LED NE555 | €8.20 | €8.20 | €7.95 | €7.95 | €7.50 | €7.50 | €7.25 | €7.25 | €6.99 | €6.99 | €6.99 | €6.99 |\n\
| EMSea exercise board | €12.40 | €12.40 | €12.10 | €11.90 | €11.90 | €11.50 | €11.50 | €11.30 | €11.30 | €11.09 | €11.09 | €11.09 |\n\n\
The DIY board has been the cheapest all year.";

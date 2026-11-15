//! Each TCP connection the listener accepts: `ensemblr_fleet::accept` with the list's `admits`, then `connection::serve` over the halves, tagged with the peer's key. Written in part D2.

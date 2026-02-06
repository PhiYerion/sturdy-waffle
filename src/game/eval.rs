// holdem_eval.rs
//
// Minimal, dependency-free Texas Hold'em evaluator.
// Top-level API:
//   pub fn winner(board: &[Card; 5], hands: &[[Card; 2]]) -> Option<usize>
//
// Returns None on tie or if hands is empty.

use itertools::Itertools;

use crate::game::deck::{Card, Rank};

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HandRank {
    // 8..0 (higher is better):
    // 8 SF, 7 Quads, 6 FH, 5 Flush, 4 Straight, 3 Trips, 2 TwoPair, 1 Pair, 0 High
    cat: u8,
    tb: [u8; 5], // high-to-low tie breaks, padded with 0
}

fn straight_high(uniq_desc: [u8; 5]) -> Option<u8> {
    // uniq_desc must be 5 unique ranks in descending order.
    let h = uniq_desc[0];
    if uniq_desc[1] == h - 1
        && uniq_desc[2] == h - 2
        && uniq_desc[3] == h - 3
        && uniq_desc[4] == h - 4
    {
        return Some(h);
    }
    // Wheel: A,5,4,3,2
    if uniq_desc == [14, 5, 4, 3, 2] {
        return Some(5);
    }
    None
}

fn eval5(cards: [&Card; 5]) -> HandRank {
    let s0 = cards[0].suit;
    let flush = cards.iter().all(|c| c.suit == s0);

    let mut r = [0u8; 5];
    for (i, c) in cards.iter().enumerate() {
        r[i] = Rank::rv(c.rank);
    }
    r.sort_unstable_by(|a, b| b.cmp(a)); // desc

    let mut cnt = [0u8; 15];
    for &x in &r {
        cnt[x as usize] += 1;
    }

    // collect unique ranks (desc) into fixed array (fill with 0)
    let mut uniq = [0u8; 5];
    let mut ulen = 0usize;
    for &x in &r {
        if ulen == 0 || uniq[ulen - 1] != x {
            uniq[ulen] = x;
            ulen += 1;
        }
    }

    let straight = if ulen == 5 { straight_high(uniq) } else { None };

    if flush {
        if let Some(h) = straight {
            return HandRank {
                cat: 8,
                tb: [h, 0, 0, 0, 0],
            };
        }
    }

    // groups as (count, rank), sorted by count desc then rank desc
    let mut g = [(0u8, 0u8); 5];
    let mut glen = 0usize;
    for rank in (2u8..=14).rev() {
        let c = cnt[rank as usize];
        if c != 0 {
            g[glen] = (c, rank);
            glen += 1;
        }
    }
    g[..glen].sort_unstable_by(|(ca, ra), (cb, rb)| cb.cmp(ca).then_with(|| rb.cmp(ra)));

    let top = g[0];
    let snd = if glen > 1 { g[1] } else { (0, 0) };

    // helper: highest kickers excluding some ranks
    #[inline]
    fn kickers(cnt: &[u8; 15], excl: &[u8], need: usize) -> [u8; 3] {
        let mut out = [0u8; 3];
        let mut k = 0usize;
        'outer: for r in (2u8..=14).rev() {
            if cnt[r as usize] == 0 {
                continue;
            }
            for &e in excl {
                if e == r {
                    continue 'outer;
                }
            }
            out[k] = r;
            k += 1;
            if k == need {
                break;
            }
        }
        out
    }

    if top.0 == 4 {
        let quad = top.1;
        let k = kickers(&cnt, &[quad], 1)[0];
        return HandRank {
            cat: 7,
            tb: [quad, k, 0, 0, 0],
        };
    }

    if top.0 == 3 && snd.0 >= 2 {
        return HandRank {
            cat: 6,
            tb: [top.1, snd.1, 0, 0, 0],
        };
    }

    if flush {
        return HandRank { cat: 5, tb: r };
    }

    if let Some(h) = straight {
        return HandRank {
            cat: 4,
            tb: [h, 0, 0, 0, 0],
        };
    }

    if top.0 == 3 {
        let ks = kickers(&cnt, &[top.1], 2);
        return HandRank {
            cat: 3,
            tb: [top.1, ks[0], ks[1], 0, 0],
        };
    }

    if top.0 == 2 && snd.0 == 2 {
        let hi = top.1;
        let lo = snd.1;
        let k = kickers(&cnt, &[hi, lo], 1)[0];
        return HandRank {
            cat: 2,
            tb: [hi, lo, k, 0, 0],
        };
    }

    if top.0 == 2 {
        let ks = kickers(&cnt, &[top.1], 3);
        return HandRank {
            cat: 1,
            tb: [top.1, ks[0], ks[1], ks[2], 0],
        };
    }

    HandRank { cat: 0, tb: r }
}

fn best_n<'a>(cards: impl IntoIterator<Item = &'a Card>) -> HandRank {
    cards
        .into_iter()
        .combinations(5)
        .map(|c| eval5([c[0], c[1], c[2], c[3], c[4]]))
        .max()
        .unwrap_or(HandRank { cat: 0, tb: [0; 5] })
}

pub fn best_rank(board: &[Card], hand: &[Card; 2]) -> HandRank {
    best_n(board.iter().chain(hand.iter()))
}

pub fn rank_label(rank: HandRank) -> &'static str {
    match rank.cat {
        8 => "Straight Flush",
        7 => "Four of a Kind",
        6 => "Full House",
        5 => "Flush",
        4 => "Straight",
        3 => "Three of a Kind",
        2 => "Two Pair",
        1 => "Pair",
        _ => "High Card",
    }
}

pub fn winner<'a>(board: &[Card], cards: impl IntoIterator<Item = &'a [Card; 2]>) -> Option<usize> {
    let mut tied = false;

    let best = cards
        .into_iter()
        .enumerate()
        .map(|(i, hand)| (i, best_n(board.iter().chain(hand.iter()))))
        .fold(None, |acc, cur| match acc {
            None => Some(cur),
            Some((bi, br)) => match cur.1.cmp(&br) {
                core::cmp::Ordering::Greater => {
                    tied = false;
                    Some(cur)
                }
                core::cmp::Ordering::Equal => {
                    tied = true;
                    Some((bi, br))
                }
                core::cmp::Ordering::Less => Some((bi, br)),
            },
        })?;

    (!tied).then_some(best.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::deck::{Card, Rank, Suit};

    #[test]
    fn winner_returns_best_hand_index() {
        let board = [
            Card { rank: Rank::Ace, suit: Suit::Hearts },
            Card { rank: Rank::King, suit: Suit::Spades },
            Card { rank: Rank::Queen, suit: Suit::Diamonds },
            Card { rank: Rank::Jack, suit: Suit::Clubs },
            Card { rank: Rank::Two, suit: Suit::Hearts },
        ];
        let h1 = [
            Card { rank: Rank::Ten, suit: Suit::Hearts },
            Card { rank: Rank::Nine, suit: Suit::Hearts },
        ];
        let h2 = [
            Card { rank: Rank::Two, suit: Suit::Clubs },
            Card { rank: Rank::Three, suit: Suit::Clubs },
        ];
        let res = winner(&board, [&h1, &h2]);
        assert_eq!(res, Some(0));
    }

    #[test]
    fn tie_returns_none() {
        let board = [
            Card { rank: Rank::Ace, suit: Suit::Hearts },
            Card { rank: Rank::King, suit: Suit::Spades },
            Card { rank: Rank::Queen, suit: Suit::Diamonds },
            Card { rank: Rank::Jack, suit: Suit::Clubs },
            Card { rank: Rank::Nine, suit: Suit::Hearts },
        ];
        let h1 = [
            Card { rank: Rank::Two, suit: Suit::Clubs },
            Card { rank: Rank::Three, suit: Suit::Diamonds },
        ];
        let h2 = [
            Card { rank: Rank::Two, suit: Suit::Hearts },
            Card { rank: Rank::Three, suit: Suit::Spades },
        ];
        let res = winner(&board, [&h1, &h2]);
        assert_eq!(res, None);
    }
}

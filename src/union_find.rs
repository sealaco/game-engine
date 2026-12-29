//! The piece a cell belongs to, for rules that join cells (`piece[k] == k` marks a piece's root).

/// The root of the piece holding `k`, shortening the path on the way.
pub fn root(piece: &mut [usize], mut k: usize) -> usize {
    while piece[k] != k {
        piece[k] = piece[piece[k]];
        k = piece[k];
    }
    k
}

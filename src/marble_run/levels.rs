//! Marble Run's levels: each a chain of a fixed length on a track of its own, to clear with as few shots as you can.
//! A track is its corners (the start above the field first, the hole last; every leg runs along an axis) and the shooter's place.
//! A chain is its letters, in the order the marbles roll in: `rbygvw` a marble of that colour (red, blue, yellow, green,
//! violet, white), the same in capitals frozen, `#` a stone, `*` a bomb. `tunnels` are stretches of the track, in thousandths
//! of its length. `speed` is the chain's (units a second); `stars` the most shots used for three and for two.
//! Every level is won by the computer's play (`tests/marble_run_levels.rs`), which sets the stars.

pub struct Track {
    pub corners: &'static [[i64; 2]],
    pub at: [i64; 2],
}

pub struct Level {
    pub track: usize,
    pub chain: &'static str,
    pub speed: i64,
    pub tunnels: &'static [[i64; 2]],
    pub stars: [i64; 2],
}

pub const TRACKS: &[Track] = &[
    // 0 U: down the left, along the bottom, up the right to the hole; the shooter in the middle
    Track { corners: &[[150, -80], [150, 1330], [850, 1330], [850, 170]], at: [500, 740] },
    // 1 Snake: three lanes, the shooter between the second and the third
    Track { corners: &[[150, -80], [150, 250], [850, 250], [850, 700], [150, 700], [150, 1150], [850, 1150]], at: [500, 925] },
    // 2 Spiral: two turns in to a hole by the shooter's pocket
    Track { corners: &[[100, -80], [100, 1400], [900, 1400], [900, 100], [260, 100], [260, 1250], [740, 1250], [740, 300], [420, 300]], at: [500, 760] },
    // 3 Wave: down, back up and down again; the shooter between the second lane and the third, which ends in the hole
    Track { corners: &[[150, -80], [150, 1250], [500, 1250], [500, 250], [850, 250], [850, 1250]], at: [675, 750] },
    // 4 Loop: round the shooter and back to a hole by where the chain came in
    Track { corners: &[[150, -80], [150, 1330], [850, 1330], [850, 200], [330, 200]], at: [500, 790] },
    // 5 Switchback: four lanes down the field, the shooter between the third and the last, which ends in the hole
    Track { corners: &[[100, -80], [100, 200], [560, 200], [560, 480], [100, 480], [100, 760], [900, 760], [900, 1240], [480, 1240]], at: [500, 1000] },
];

pub const LEVELS: &[Level] = &[
    // 1
    Level { track: 0, chain: "rrybrryyrbrrbbryybyyrbby", speed: 28, tunnels: &[], stars: [17, 24] },
    // 2
    Level { track: 0, chain: "rrbyyrbgygryygbbrrggbgyybbgbgy", speed: 30, tunnels: &[], stars: [34, 47] },
    // 3
    Level { track: 0, chain: "bbgrggyggbgrryyggyyrrygyygbrbyrbyygr", speed: 34, tunnels: &[], stars: [39, 54] },
    // 4
    Level { track: 1, chain: "rrbbybrrbrryrryybrryybyybbyy", speed: 30, tunnels: &[], stars: [29, 40] },
    // 5
    Level { track: 1, chain: "ggbbrrgrgbrrbggbyryyryyggbbrry", speed: 32, tunnels: &[], stars: [34, 47] },
    // 6
    Level { track: 1, chain: "ryygyybgrryryybbyyrybrbyygbbygbrrg", speed: 38, tunnels: &[], stars: [60, 83] },
    // 7
    Level { track: 0, chain: "ygrrbbyyg#rrggyyg#yybbrbg#bbrggrry", speed: 34, tunnels: &[], stars: [24, 33] },
    // 8
    Level { track: 1, chain: "bbrrggbg#ryggyy#grrgb#rbbggbgg", speed: 36, tunnels: &[], stars: [67, 92] },
    // 9
    Level { track: 1, chain: "gyyrryrb#grrgg#bgygg#rrggy#rggyygr", speed: 38, tunnels: &[], stars: [41, 56] },
    // 10
    Level { track: 2, chain: "rrbgbbrryybbyybbggrrybbgybggbrrgbbrrbggb", speed: 55, tunnels: &[], stars: [24, 33] },
    // 11
    Level { track: 2, chain: "ggvvgbbrrgvvrryggbyryyryvvrrggrrvvggyyrrbbggbbvvbb", speed: 60, tunnels: &[], stars: [26, 36] },
    // 12
    Level { track: 2, chain: "ggyyggvvb#yrbbyrry#ggbvrvgv#rryyvrr#vvggvvrb#rrvryyvgg", speed: 62, tunnels: &[], stars: [49, 67] },
    // 13
    Level { track: 0, chain: "yybbrryyg*bbygyygg*ygybbyy*yybbyyggb", speed: 36, tunnels: &[], stars: [15, 20] },
    // 14
    Level { track: 1, chain: "rvyyggv*ryy*byy*ryg#rry#vbb#vvrryr", speed: 40, tunnels: &[], stars: [80, 110] },
    // 15
    Level { track: 2, chain: "bbyybyy*gbbyy*vggyy*vrryr*bbgg#vvyyg#ryrgg#rbbvg#rggyvvg", speed: 62, tunnels: &[], stars: [39, 54] },
    // 16
    Level { track: 3, chain: "yybbyybbryyggryybybyyrbyyrryggrrbgrg", speed: 38, tunnels: &[], stars: [45, 62] },
    // 17
    Level { track: 3, chain: "vvyyvrb#yyggb#yyrr#vgyy*yyvgg*yygg*bbggyyg", speed: 42, tunnels: &[], stars: [69, 96] },
    // 18
    Level { track: 3, chain: "bbyyggyyrrbbyvggrrvvyvvgvvbbggvvyyvggrrggrbrgg", speed: 48, tunnels: &[], stars: [98, 135] },
    // 19
    Level { track: 0, chain: "rrggbrryYrbbyyRrggybgGrggbbRggbbrryy", speed: 36, tunnels: &[], stars: [36, 49] },
    // 20
    Level { track: 1, chain: "bbrbbrrGgbyygGrrbbYyggyyBbyygbyg", speed: 40, tunnels: &[], stars: [36, 49] },
    // 21
    Level { track: 4, chain: "bbgbgvvRrggbRrgrVryyrRggvv#bbr#ggvvgyg", speed: 40, tunnels: &[], stars: [30, 42] },
    // 22
    Level { track: 4, chain: "bbggyrrybgrryyrryygybbrryggbbggygg", speed: 36, tunnels: &[], stars: [34, 47] },
    // 23
    Level { track: 4, chain: "yrrvbyyvrrggybvvbyyggvgbbgvvrrvvrrggyy", speed: 40, tunnels: &[[380, 470]], stars: [46, 63] },
    // 24
    Level { track: 1, chain: "gbbyrbyrRbggryByyryyRrbgyyRbyvbybb", speed: 42, tunnels: &[[470, 560]], stars: [54, 74] },
    // 25
    Level { track: 2, chain: "grrggyYrrbVvyvVryyBrrvRrbvVggy#gg#brr#bbg#vvy*ggr*yvb*yyrrgb", speed: 66, tunnels: &[], stars: [50, 69] },
    // 26
    Level { track: 0, chain: "wwvbggVvbGbrBbvGgrRvv#wy#gr#ygbbwr", speed: 42, tunnels: &[[400, 480]], stars: [77, 107] },
    // 27
    Level { track: 4, chain: "gyyggbBrVvgGrGgyBvVyr*v*b*bb*g#yg#r#bvvrry", speed: 48, tunnels: &[[380, 470]], stars: [33, 45] },
    // 28
    Level { track: 1, chain: "rvbbggBbRrVyBbVwVvBb#y#y#v#y#vygwbb", speed: 48, tunnels: &[[470, 560]], stars: [78, 108] },
    // 29
    Level { track: 2, chain: "vvyyggRwwgGbbvWvvyYggYvggRyyg#vg#yww#rrv#brr*wv*rvv*byy*gbbvvr", speed: 66, tunnels: &[[500, 570]], stars: [145, 200] },
    // 30
    Level { track: 4, chain: "vvbrrvVbBvGwwGgWwRw#yy#g#r#vv*y*v*r*gvvwwb", speed: 48, tunnels: &[[300, 380]], stars: [64, 89] },
    // 31
    Level { track: 5, chain: "grbryygryryyrybgrbrrygyrgyygbggybr", speed: 34, tunnels: &[], stars: [69, 96] },
    // 32
    Level { track: 5, chain: "rrbgb#vgvrvgy#vbvyvbrrbyby#vgvggrg", speed: 38, tunnels: &[], stars: [110, 152] },
    // 33
    Level { track: 0, chain: "ryyrbybyyryrbbyrrybyybbyrryr", speed: 28, tunnels: &[], stars: [28, 38] },
    // 34
    Level { track: 3, chain: "gbryyGrryvbrgvVbbgrbgrBbggbbRvbyvggybRvbrbvbvg", speed: 42, tunnels: &[], stars: [182, 252] },
    // 35
    Level { track: 4, chain: "vbbvrygrgrb*gyvrvgrg*bgygrgv*yggrrggbbgv", speed: 46, tunnels: &[[300, 380]], stars: [43, 60] },
    // 36
    Level { track: 1, chain: "vgwgbyw#vgwvv#wvyybww#byb#yrwvwwyb", speed: 38, tunnels: &[], stars: [134, 186] },
    // 37
    Level { track: 2, chain: "bgyrrvRbvrvgrryyRgrvyrvRgvrvvYrgrvgbygvrvBvgRvvgbrvrvrVgyvybyvybBggrvb", speed: 64, tunnels: &[[450, 520]], stars: [171, 236] },
    // 38
    Level { track: 5, chain: "gbyggrrggyryygyrygrbyyrbrr", speed: 30, tunnels: &[], stars: [30, 42] },
    // 39
    Level { track: 1, chain: "rrb*grvrv*rrggvvr#gvyg#vbrgyb*ggbr", speed: 36, tunnels: &[], stars: [86, 119] },
    // 40
    Level { track: 0, chain: "ryryGrgRvggRrggvyVygvRrYbggbyBvggYvvrr", speed: 40, tunnels: &[[400, 480]], stars: [84, 116] },
    // 41
    Level { track: 3, chain: "yvyyVvgg#yvgrybGrvrv*yvg*rvrr*gvrYbyv#vgbyrr", speed: 42, tunnels: &[[200, 280], [520, 600]], stars: [63, 87] },
    // 42
    Level { track: 4, chain: "vggByvvgvVbvyYbrbYbvyrv#bbvg#rbBgrbrbGvbbr", speed: 46, tunnels: &[], stars: [132, 182] },
    // 43
    Level { track: 1, chain: "ggbbrbrbrrbbrrbrbgrgrbbrgrrggb", speed: 32, tunnels: &[], stars: [28, 38] },
    // 44
    Level { track: 2, chain: "gywyWbygy*gvvGrrbvyrGgw#ywy#yrbv*wrwbrg*rrygvWbyYggwr*grgg#wvwrrVyv#gbgvyb", speed: 66, tunnels: &[[350, 420]], stars: [171, 236] },
    // 45
    Level { track: 5, chain: "grvrggrrg*grbybb*bbggbbg*vygvyyryv", speed: 48, tunnels: &[[300, 380], [640, 720]], stars: [91, 126] },
    // 46
    Level { track: 3, chain: "vbbvry*rgrby*yvrvgr#ybgyg#gv*yggrrg#bbgvgg", speed: 42, tunnels: &[], stars: [97, 134] },
    // 47
    Level { track: 1, chain: "rgg#w#yRw*r*v#rVwYbVr*gVrYw*b#yrbr", speed: 52, tunnels: &[[470, 560]], stars: [84, 116] },
    // 48
    Level { track: 0, chain: "ggbyybbybyrrbrygbbygrygyrrgyryygbryg", speed: 32, tunnels: &[], stars: [50, 69] },
    // 49
    Level { track: 2, chain: "ryrygw*grvgWggwRwrg*vwyv#gvrrybGgbyb#ggwg#vwvRrgbgGyrrwvyw*gyw*gbwgYrbb#yywwbg", speed: 66, tunnels: &[[300, 370], [620, 690]], stars: [124, 171] },
    // 50
    Level { track: 4, chain: "rggBwGy#w*rBvb#vWy*v*vGvRywGb#yRb#r*r#gyry", speed: 50, tunnels: &[[250, 320], [600, 670]], stars: [71, 98] },
];

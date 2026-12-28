// ViceDeck - a UI for CptnTrainer. Derived from CptnMath - CptnTrainer
// https://github.com/CptnMathh/CptnTrainer
// License: GNU Affero General Public License v3 with additional terms.
// ViceDeck's own parts: Copyright (C) 2026 DeathshotOfficial
//! What a car costs, in dollars: about what the real one it is modelled on
//! goes for, the old ones as well-kept used cars.

/// Model and price.
#[rustfmt::skip]
const PRICES: &[(&str, u32)] = &[
    // Cars
    ("buffalo", 14_500), ("buffalo6", 38_000), ("meritlx", 19_500), ("golfcarthotrod", 12_500), ("hustler", 48_000), ("hermes", 38_000),
    ("stanier55", 46_000), ("slamvan", 42_000), ("devanity", 92_000), ("sungrazer", 165_000), ("mambagt", 285_000), ("coquette2", 88_000),
    ("buccaneer", 34_000), ("chino", 52_000), ("dominatorclassic", 48_000), ("yosemite", 32_000), ("dominatorbuggy", 26_000), ("transgressor", 36_000),
    ("stallion", 44_000), ("gauntlet5", 72_000), ("parkland", 18_000), ("tulip", 29_000), ("deviant", 68_000), ("bfinjection4", 17_500),
    ("vamos", 24_500), ("manana", 16_500), ("bandito", 15_500), ("phoenix", 46_000), ("tulip2", 19_500), ("impaler6", 12_500),
    ("ruiner", 14_500), ("emperor", 6_200), ("blista2", 11_500), ("futo", 28_000), ("woodland", 7_500), ("sentinelclassic2", 24_000),
    ("cometretro", 118_000), ("elegy", 68_000), ("lasso", 8_500), ("patriot3", 58_000), ("grouse", 6_800), ("arcturus", 4_200),
    ("hellion", 14_800), ("impaler5", 21_500), ("cheetah2", 175_000), ("infernus2", 320_000), ("penumbraff", 13_500), ("feroci", 4_800),
    ("stanier", 5_200), ("cavalcade3", 82_000), ("primo", 16_500), ("vstr", 62_000), ("paragon", 215_000), ("schafters", 118_000),
    ("schafter3", 104_000), ("schutzen", 96_000), ("xls", 94_000), ("greta", 31_000), ("banshee", 112_000), ("bogan", 43_000),
    ("dorado", 52_000), ("gauntlet4", 86_000), ("gresleyxt", 41_000), ("swamp", 38_000), ("jubilee", 345_000), ("windsor2", 368_000),
    ("mesa", 36_000), ("raiden", 89_000), ("akane", 29_000), ("granger", 58_000), ("granger3600lx", 84_000), ("vigero3", 78_000),
    ("chavosxs", 33_000), ("sugoi", 37_000), ("landstalker2", 81_000), ("sultan", 32_000), ("vectre", 56_000), ("fr36", 34_000),
    ("baller2", 92_000), ("baller8", 136_000), ("zorrusso", 980_000), ("carbonizzare", 265_000), ("italirsx", 540_000), ("coquette", 74_000),
    ("coquette4", 92_000), ("allander", 27_000), ("asterope2", 28_000), ("intruder", 21_000), ("penumbra", 24_000), ("outlaw", 26_000),
    ("blazer4", 14_000), ("drafter", 128_000), ("animus", 76_000), ("tailgater2", 64_000), ("jugular", 148_000), ("tempesta", 285_000),
    ("toros", 245_000), ("vitello", 330_000), ("astron", 104_000), ("comet7", 142_000), ("growler", 87_000), ("neon", 112_000),
    ("furia", 460_000), ("emerus", 890_000), ("wymankitcar", 34_000), ("pmp700", 39_000), ("willard", 23_000), ("thrax", 2_400_000),
    ("aleutian", 88_000), ("dominator", 46_000), ("dominator7", 52_000), ("dominator9", 64_000), ("guardiantx2", 96_000), ("lowline", 21_000),
    ("marshall", 165_000), ("montagne", 54_000), ("montagnexl", 61_000), ("stanierg2", 12_000), ("zion2", 58_000), ("cypher", 72_000),
    ("reblagts", 108_000),
    // Motorcycles and bicycles
    ("enduro", 6_500), ("cliffhanger", 14_500), ("aphid", 5_200), ("erode", 1_400), ("scorcher", 650), ("double", 14_800),
    ("tribike", 3_200), ("avarus", 17_500), ("manchez", 9_200), ("sanchez", 6_800), ("carbonrs", 16_500), ("nimbe", 3_400),
    ("sfb1000", 13_800), ("alvinov1", 28_500), ("esskey", 10_500), ("lectro", 15_500), ("pulsebike", 2_400), ("eboost", 1_900),
    ("ragno", 4_800), ("bmx", 380), ("cruiser", 420), ("crusher", 550), ("lombike", 700), ("nightblade2", 21_500),
    ("sovereign107", 24_500), ("zombieb", 19_500), ("fcr", 14_200),
    // Trucks, vans and utility
    ("declasse500", 36_000), ("ganado", 24_000), ("reclaimerclassic", 48_000), ("riataclassic", 62_000), ("picador", 27_000), ("youga2", 17_500),
    ("journey", 9_500), ("yougaxl", 15_500), ("towtruck", 22_000), ("walton", 6_500), ("phantom3", 78_000), ("crawler", 19_500),
    ("caddy2", 5_400), ("moocher", 4_800), ("bobcatxl", 8_200), ("rebel", 12_500), ("rancher", 11_500), ("bison4", 14_500),
    ("bison900", 17_500), ("trotter", 4_500), ("benson", 26_000), ("burrito", 8_500), ("stockade", 34_000), ("tractor2", 24_500),
    ("digger", 94_000), ("dubsta", 158_000), ("spritz", 42_000), ("mobilityscooter", 1_800), ("bison", 47_000), ("bison1800", 54_000),
    ("bison3800", 72_000), ("minivan", 34_000), ("boxville", 38_000), ("rentalbus", 62_000), ("ripley", 88_000), ("taco", 68_000),
    ("bus2_dmg", 45_000), ("bus2_frag", 45_000), ("kamacho", 58_000), ("biff", 84_000), ("hauler", 112_000), ("tiptruck", 96_000),
    ("yosemite1500", 52_000), ("verus", 13_500), ("dump", 1_400_000), ("furrowtc2350", 210_000), ("brigade", 78_000), ("airtug", 28_000),
    ("bulldozer", 310_000), ("wastelander", 145_000), ("mb210", 118_000), ("rubble", 124_000), ("contender", 64_000), ("vivanite", 43_000),
    ("forklift", 27_000), ("caddy", 11_500), ("iota", 24_000), ("mule", 58_000), ("blast", 26_000), ("crane", 680_000),
    ("packer", 148_000), ("muckspreader", 46_000), ("sprayer", 185_000), ("spreader", 52_000), ("telehandler", 98_000), ("caracara4x4", 84_000),
    ("montagnepu", 49_000), ("reclaimer", 56_000), ("riata", 61_000), ("rumpo", 36_000), ("sandking_4dr", 74_000), ("sandkingxt", 71_000),
    ("shifter", 42_000), ("shuttle", 57_000), ("speedo", 37_000), ("voyager", 29_000), ("wheelchair", 900), ("airbus", 290_000),
    ("bus2", 310_000), ("coach", 420_000),
];

/// None: nobody has put a price on it.
pub fn listed(model: &str) -> Option<i64> {
    PRICES.iter().find(|p| p.0 == model).map(|p| i64::from(p.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::garage::KINDS;

    #[test]
    fn everything_on_sale_has_one_price() {
        let sold: Vec<_> = crate::vehicles::VEHICLES.iter().filter(|v| KINDS.contains(&v.kind)).collect();
        let missing: Vec<_> = sold.iter().filter(|v| listed(v.model).is_none()).map(|v| v.model).collect();
        assert!(missing.is_empty(), "{missing:?}");
        for (i, (m, p)) in PRICES.iter().enumerate() {
            assert!(sold.iter().any(|v| v.model == *m), "{m} is not on sale");
            assert!(!PRICES[..i].iter().any(|q| q.0 == *m), "{m} twice");
            assert!((100..=5_000_000).contains(p) && p % 10 == 0, "{m} costs {p}");
        }
    }
}

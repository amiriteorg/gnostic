//! Where the look of every surface comes from: what was measured, what a data sheet or a standard gives, what was
//! calculated, and what was chosen by eye.
use crate::scene::Stuff;
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Published measurements of the material itself.
    Measured,
    /// Fitted to published spectra of whole boards, and tested on boards that the fit had not seen.
    Fitted,
    /// The same, but the light's direction is not published and had to be assumed.
    Assumed,
    /// A data sheet, a standard or a maker's guide.
    Sheet,
    /// Worked out from other values in this list with a published formula.
    Calculated,
    /// Chosen by eye, L0.
    Chosen,
}
impl Level {
    pub const ALL: [Self; 6] =
        [Self::Measured, Self::Fitted, Self::Assumed, Self::Sheet, Self::Calculated, Self::Chosen];
    pub fn words(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Fitted => "fitted to measured spectra",
            Self::Assumed => "fitted, lamp angle assumed",
            Self::Sheet => "from a data sheet",
            Self::Calculated => "calculated",
            Self::Chosen => "chosen",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Card {
    pub surface: &'static str,
    #[serde(skip)]
    pub of: &'static [Stuff],
    pub what: &'static str,
    pub value: &'static str,
    pub level: Level,
    /// It counts where the picture is made with electrons, not with light.
    pub electrons: bool,
    /// Who measured or published it, or what it was matched to.
    pub source: &'static str,
    pub link: &'static str,
}
use Level::{Assumed, Calculated, Chosen, Fitted, Measured, Sheet};
use Stuff::*;

const DATABASE: &str = "https://refractiveindex.info";
const PHOTOGRAPHS: &str = "matched by eye to photographs of boards";
const SECTIONS: &str = "matched by eye to photographs of polished sections";

const fn card(
    surface: &'static str,
    of: &'static [Stuff],
    what: &'static str,
    value: &'static str,
    level: Level,
    [source, link]: [&'static str; 2],
) -> Card {
    Card { surface, of, what, value, level, electrons: false, source, link }
}
const fn beam(
    surface: &'static str,
    of: &'static [Stuff],
    what: &'static str,
    value: &'static str,
    level: Level,
    [source, link]: [&'static str; 2],
) -> Card {
    Card { surface, of, what, value, level, electrons: true, source, link }
}
/// Whose spectra the mask and the moulding compound were fitted to.
const BOARDS: [&str; 2] = [
    "Arbash and others 2024, PCB-Vision: spectra of real boards, CC BY 4.0",
    "https://zenodo.org/records/10617721",
];
const TABLE: [&str; 2] =
    ["Lin and Joy 2005, table 1, from all measurements of each element", "https://doi.org/10.1002/sia.2107"];
const COLLECTION: &str = "https://www.classe.cornell.edu/~critten/cesrta/ecloud/doc/DCJoy_database_04_02.doc";
const INSULATORS: [&str; 2] = [
    "the lower end of 10 to 20 nm for insulators after Seiler",
    "https://www.globalsino.com/EM/page4799.html",
];
const RESINS: &[Stuff] = &[Mask, Prepreg, Core, Substrate, Mould, Case, Ink, Mark, Table];

const FR4: &[Stuff] = &[Prepreg, Core];
const BARE: &[Stuff] = &[Copper, Wall, Teeth];
const PLATED: &[Stuff] = &[Gold, Lining];
const JOINED: &[Stuff] = &[Solder, Tin];
const DIE: &[Stuff] = &[Face, Cells];

/// Every surface, property by property.
pub static CARDS: &[Card] = &[
    card(
        "Solder mask",
        &[Mask],
        "colour",
        "absorbs 34.5, 6.7 and 16.9 per mm of red, green and blue; copper under it loses no light in its pits",
        Fitted,
        BOARDS,
    ),
    card(
        "Solder mask",
        &[Mask],
        "light of its own pigment",
        "0.8 per mm thrown back at 550 nm, less in red and more in blue as particles far smaller than a wavelength do",
        Chosen,
        ["between two boards of the same spectra, which ask for 0.8 and for about 2", BOARDS[1]],
    ),
    card(
        "Solder mask",
        &[Mask],
        "gloss",
        "index 1.52, roughness 0.03",
        Chosen,
        ["usual for a cured epoxy", ""],
    ),
    card(
        "Solder mask",
        &[Mask],
        "thickness",
        "21 µm on a track 0.2 mm wide, 25 on 0.4 mm, 35 on wide copper, 14 to 20 at its edges, 45 to 53 beside it",
        Calculated,
        [
            "levelling of a wet coat, set on a section of Grosshardt and others 2019; three other sections are met to 31, -16 and 76 %",
            "https://doi.org/10.1186/s42649-019-0009-1",
        ],
    ),
    card(
        "Solder mask",
        &[Mask],
        "waves",
        "a check of 0.35 µm over the cloth, waves of 0.5 µm over 2.6 mm, sunk into closed vias by a third of their radius",
        Chosen,
        ["matched by eye to photographs of boards; no measurement of the waves was found", ""],
    ),
    card(
        "Dust",
        &[Mask],
        "all",
        "grey flakes 60 to 160 µm wide, one on every 15 mm², none on the slopes beside copper",
        Chosen,
        ["what settles on a board in an ordinary room", ""],
    ),
    card(
        "Laminate",
        FR4,
        "glass cloth",
        "style 2116, 60 by 58 yarns per inch, 94 µm; style 7628, 44 by 31 yarns per inch, 173 µm",
        Sheet,
        [
            "Isola, Glass Fabric, April 2022",
            "https://www.isola-group.com/wp-content/uploads/Isola-Glass-Fabric-04_2022.pdf",
        ],
    ),
    card(
        "Laminate",
        FR4,
        "glass filaments",
        "7 µm in 2116, 9 µm in 7628",
        Sheet,
        [
            "ASTM D578, filament letters E and G",
            "https://cdn.standards.iteh.ai/samples/2823/c55d8d4af2ff42d88dfeedebc004524c/ASTM-D578-00.pdf",
        ],
    ),
    card(
        "Laminate",
        FR4,
        "colours on a cut face, yarn shape",
        "yarns fill 0.90 of their pitch",
        Chosen,
        [SECTIONS, ""],
    ),
    card(
        "Laminate",
        FR4,
        "colour from above",
        "0.39, 0.34, 0.14 below its skin over glass; light that wanders under copper beside it is lost, all but 4, 7 and 38 % where copper lies all around",
        Chosen,
        [
            "red and green set on a photograph of edge contacts by D-Kuru with a calculation of the wandering light, blue by eye",
            "https://commons.wikimedia.org/wiki/File:Sapphire_Radeon_HD_5870_%E2%80%93_CrossFire_connection_PNr%C2%B00312.jpg",
        ],
    ),
    card(
        "Drilled wall",
        &[Prepreg, Core, Wall, Lining],
        "roughness",
        "14 µm from its highest to its lowest place over the board's thickness, in waves of 31 and 5 µm",
        Chosen,
        [
            "two thirds of a drill maker's 20.9 µm, because photographs of sections show less",
            "https://www.uniontool.co.jp/en/product/drill_router/technical_info/evaluation/inner_wall.html",
        ],
    ),
    card(
        "Copper",
        BARE,
        "colour",
        "refractive index of copper",
        Measured,
        ["Johnson and Christy 1972", DATABASE],
    ),
    card(
        "Copper",
        BARE,
        "colour of its oxide",
        "refractive index of cuprous oxide",
        Measured,
        ["Querry 1985", DATABASE],
    ),
    card("Copper", BARE, "oxide thickness", "10 nm", Chosen, ["days in air", ""]),
    card(
        "Copper",
        BARE,
        "sloped sides",
        "etch factor 3.3",
        Sheet,
        [
            "JLCPCB, etch factor 2.5 to 3.5",
            "https://jlcpcb.com/blog/how-etch-factor-controls-pcb-trace-width",
        ],
    ),
    card(
        "Copper",
        BARE,
        "teeth on the side that is bonded",
        "5.7 µm high (Rz), 5 µm apart",
        Sheet,
        [
            "35 µm foil with Rz of 5 to 6 µm, JX JTCS-P1; the distance is chosen",
            "https://insulectro.com/wp-content/uploads/2023/08/JX-JTCS-P1-Grade-3-foil-TDS.pdf",
        ],
    ),
    card(
        "Copper",
        BARE,
        "etched edges",
        "stray by 1.5 µm over 31 µm and 0.7 µm over 5 µm",
        Chosen,
        [SECTIONS, ""],
    ),
    card(
        "Copper",
        BARE,
        "gloss, grain, line between foil and plating",
        "roughness 0.11 where polished, 0.34 in a drilled hole and on the bonded side; line 0.55 µm wide, half way up",
        Chosen,
        [SECTIONS, ""],
    ),
    card(
        "Pad finish",
        PLATED,
        "colour",
        "refractive index of gold",
        Measured,
        ["Johnson and Christy 1972", DATABASE],
    ),
    card(
        "Pad finish",
        PLATED,
        "layers",
        "ENIG: 3 to 6 µm of nickel under at least 0.05 µm of gold",
        Sheet,
        ["IPC-4552", "https://webstore.ansi.org/preview-pages/IPC/preview_IPC-4552A.pdf"],
    ),
    card(
        "Pad finish",
        PLATED,
        "grain and waves",
        "roughness 0.20, in the hole 0.17",
        Chosen,
        [PHOTOGRAPHS, ""],
    ),
    card("Legend", &[Ink], "all", "white, 14 µm thick, rim 12 µm wide", Chosen, [PHOTOGRAPHS, ""]),
    card(
        "Solder and tin",
        JOINED,
        "colour",
        "reflectance of freshly polished tin: 0.750 0.713 0.592, level beyond 600 nm",
        Measured,
        [
            "Coblentz and Stair 1930, read off figure 3",
            "https://nvlpubs.nist.gov/nistpubs/jres/4/jresv4n2p189_A2b.pdf",
        ],
    ),
    card(
        "Solder and tin",
        JOINED,
        "fillets, grain and gloss",
        "concave, roughness 0.05; tin ends 0.13, rounded by 120 µm on a 0.8 mm body, their rim 64 µm farther back at the sides",
        Chosen,
        [PHOTOGRAPHS, ""],
    ),
    card(
        "Solder and tin",
        &[Solder],
        "dots and grey seam on a cut face",
        "dots 3.6 µm apart where the solder froze last, a seam of copper and tin 3 µm thick at the pads",
        Chosen,
        [
            "matched by eye to figure 5b of Daszki and Gourlay 2020",
            "https://doi.org/10.1007/s11664-020-08508-w",
        ],
    ),
    card(
        "Capacitor body",
        &[Ceramic],
        "all",
        "brown ceramic, corners rounded by 68 µm on a 0.8 mm body",
        Chosen,
        [PHOTOGRAPHS, ""],
    ),
    card(
        "Moulding compound",
        &[Mould, Case, Mark],
        "filler grain",
        "5 to 30 µm",
        Sheet,
        [
            "Momentive, spherical silica",
            "https://www.momentivetech.com/products/ceramics/ceramic-powders-solids/ceramic-powders/spherical-oxide-powders/spherical-silica",
        ],
    ),
    card(
        "Moulding compound",
        &[Case, Mark],
        "colour",
        "reflects 9.2 % below its skin; allowed by the boards are 8.9 to 13.9 %",
        Assumed,
        BOARDS,
    ),
    card(
        "Moulding compound",
        &[Case, Mark],
        "gloss, laser marks",
        "roughness 0.42; marks reflect 30 % below their skin, roughness 0.60",
        Chosen,
        [PHOTOGRAPHS, ""],
    ),
    card(
        "Moulding compound",
        &[Mould],
        "filler on a cut face",
        "balls of silica up to 60 µm wide on about four tenths of the face, black resin between them that reflects 0.7 %; real compounds hold more, much of it finer",
        Chosen,
        ["matched by eye to photographs of cut packages", ""],
    ),
    card(
        "Package substrate",
        &[Substrate],
        "glass cloth",
        "three layers of style 1080, 60 by 47 yarns per inch, 64 µm, filaments of 5 µm; which style is in this package is assumed",
        Sheet,
        [
            "Isola, Glass Fabric, April 2022",
            "https://www.isola-group.com/wp-content/uploads/Isola-Glass-Fabric-04_2022.pdf",
        ],
    ),
    card(
        "Package substrate",
        &[Substrate],
        "colours",
        "dark green outside, the resin and glass of the board on a cut face",
        Chosen,
        [PHOTOGRAPHS, ""],
    ),
    card(
        "Silicon",
        &[Silicon],
        "colour",
        "refractive index of silicon at about 630, 532 and 460 nm",
        Measured,
        ["Aspnes and Studna 1983", "https://doi.org/10.1103/PhysRevB.27.985"],
    ),
    card(
        "Silicon",
        &[Silicon],
        "gloss",
        "roughness 0.08",
        Chosen,
        ["a polished wafer that was sawn and handled", ""],
    ),
    card(
        "Oxide on a cut face",
        &[Oxide],
        "all",
        "dark blue",
        Chosen,
        ["only its upper face is calculated; a layer of 1.8 µm hardly shows from the side", ""],
    ),
    card(
        "Die surface",
        DIE,
        "colour",
        "calculated for every angle and wavelength from the thickness and the refractive indices of the layers",
        Calculated,
        [
            "Airy's formula for a clear film; Born and Wolf, Principles of Optics, section 7.6",
            "https://doi.org/10.1017/CBO9781139644181",
        ],
    ),
    card(
        "Die surface",
        DIE,
        "refractive index of the oxide",
        "1.47 at 460 nm to 1.46 at 630 nm",
        Measured,
        ["Malitson 1965", "https://doi.org/10.1364/JOSA.55.001205"],
    ),
    card(
        "Die surface",
        DIE,
        "refractive index of the silicon",
        "table from 380 to 780 nm",
        Measured,
        ["Green 2008", "https://doi.org/10.1016/j.solmat.2008.06.009"],
    ),
    card(
        "Die surface",
        DIE,
        "thickness of the oxide",
        "1.8 µm as in the layout's list of layers, up to about 2 % more or less from place to place",
        Chosen,
        ["assumed; it decides the colours", ""],
    ),
    card(
        "Memory array",
        &[Cells],
        "colour",
        "calculated by solving the light wave in one cell of the layout, repeated without end; light that the rows bend aside is left out",
        Calculated,
        [
            "Moharam and others 1995, rigorous coupled-wave analysis",
            "https://doi.org/10.1364/JOSAA.12.001068",
        ],
    ),
    card(
        "Memory array",
        &[Cells],
        "refractive index of titanium nitride",
        "table from 380 to 780 nm",
        Measured,
        ["Pflüger and others 1984", "https://doi.org/10.1103/PhysRevB.30.1155"],
    ),
    card(
        "Memory array",
        &[Cells],
        "refractive index of tungsten",
        "table from 380 to 780 nm",
        Measured,
        ["Werner and others 2009", "https://doi.org/10.1063/1.3243762"],
    ),
    card(
        "Memory array",
        &[Cells],
        "refractive index of the zirconium oxide",
        "2.15",
        Chosen,
        ["usual for thin films; 6 nm of it change little", ""],
    ),
    card(
        "Metal lands on the die",
        &[],
        "thickness",
        "1 µm of copper in the oxide below each post",
        Chosen,
        ["the layout file has their outline only", ""],
    ),
    beam(
        "Silicon under electrons",
        &[Silicon, Channel, Doped],
        "yield, escape depth",
        "0.44 electrons out for one of 2 keV; 2.7 nm. Others measured 0.27 to 1.58",
        Measured,
        TABLE,
    ),
    beam(
        "Tungsten under electrons",
        &[Tungsten],
        "yield, escape depth",
        "0.71 at 2 keV, 0.2 nm, from a fit over all energies. Measured at 2 keV itself: 0.75 to 0.82",
        Measured,
        TABLE,
    ),
    beam(
        "Titanium nitride under electrons",
        &[Rod, Plate],
        "yield",
        "1.25 at 2 keV",
        Measured,
        ["Hilleret and others 2000, in Joy's collection", COLLECTION],
    ),
    beam(
        "Titanium nitride under electrons",
        &[Rod, Plate],
        "escape depth",
        "0.5 nm, as for titanium",
        Chosen,
        ["Lin and Joy 2005 have the metal only", "https://doi.org/10.1002/sia.2107"],
    ),
    beam(
        "Silicon oxide under electrons",
        &[Oxide, GateOxide, Face],
        "yield",
        "0.85 at 2 keV, without the charge that such a beam leaves in glass",
        Measured,
        ["Joy and Joy 1996, in Joy's collection", COLLECTION],
    ),
    beam(
        "Silicon oxide under electrons",
        &[Oxide, GateOxide, Face, Cells],
        "escape depth",
        "10 nm",
        Chosen,
        INSULATORS,
    ),
    beam(
        "Zirconium oxide under electrons",
        &[Film],
        "yield, escape depth",
        "1.0 and 10 nm",
        Chosen,
        ["no measurement was found; between its neighbours titanium nitride and silicon oxide", ""],
    ),
    beam(
        "Other metals under electrons",
        &[Copper, Wall, Teeth, Gold, Lining, Tin, Solder],
        "yield, escape depth",
        "copper 0.83, gold 0.94, tin 0.77 at 2 keV; 0.6, 0.5 and 1.0 nm. Others measured 0.59 to 1.12 for copper, 0.71 to 1.24 for gold",
        Measured,
        TABLE,
    ),
    beam(
        "Resins and ceramic under electrons",
        RESINS,
        "yield, escape depth",
        "1.0 and 10 nm",
        Chosen,
        [
            "between acrylic glass, 1.44 at 2 keV, and polystyrene, 0.6 at 1.4 keV, in Joy's collection",
            COLLECTION,
        ],
    ),
    beam(
        "Ceramic under electrons",
        &[Ceramic],
        "yield, escape depth",
        "1.0 and 10 nm",
        Chosen,
        ["no measurement was found", ""],
    ),
    beam(
        "Electron microscope",
        &[],
        "beam",
        "2 keV, 0.8 nm wide",
        Sheet,
        [
            "ZEISS, GeminiSEM 560: 0.8 nm at 1 kV",
            "https://asset-downloads.zeiss.com/catalogs/download/mic/f41dcfa7-1fb5-4aab-9c67-104d381241a7/EN_product-flyer_GeminiSEM_560.pdf",
        ],
    ),
    beam(
        "Electron microscope",
        &[],
        "way of the beam",
        "straight for the transport mean free path (tungsten 1.4 nm, silicon 34 nm), then scattered as far as a third of its range (6 and 34 nm)",
        Calculated,
        [
            "formulas of Rutherford with screening after Joy 1995, and of Kanaya and Okayama 1972",
            "https://doi.org/10.1088/0022-3727/5/1/308",
        ],
    ),
    beam(
        "Electron microscope",
        &[],
        "share of the scattered beam",
        "each electron that comes back out knocks loose 2.5 times as many as one on its way in",
        Chosen,
        ["Reimer gives 2 to 3", "https://doi.org/10.1007/978-3-540-38967-5"],
    ),
    beam(
        "Electron microscope",
        &[],
        "detector, dose",
        "stands above the picture, a little to the left, and gets 1.6 times as much of what starts towards it and 0.4 times of what starts away; 1500 electrons a pixel",
        Chosen,
        ["usual for a detector beside the sample", ""],
    ),
    beam(
        "Electron microscope",
        &[],
        "sample",
        "cut with ions, the oxide between the parts then etched back by 80 nm; edges stray by up to 1.6 nm, metal has crystals of 24 nm; no charge",
        Chosen,
        ["usual for micrographs of memory cells", ""],
    ),
    card("Table", &[Table], "all", "grey, slightly rough", Chosen, ["a neutral background", ""]),
];

/// What is known about one matter, in light or under electrons.
pub fn of(matter: u32, electrons: bool) -> impl Iterator<Item = &'static Card> {
    CARDS.iter().filter(move |c| c.electrons == electrons && c.of.iter().any(|s| *s as u32 == matter))
}
/// How many values were measured, were fitted to spectra, come from data sheets, were calculated, and were chosen.
pub fn count() -> [usize; 5] {
    let of = |l: &[Level]| CARDS.iter().filter(|c| l.contains(&c.level)).count();
    [of(&[Measured]), of(&[Fitted, Assumed]), of(&[Sheet]), of(&[Calculated]), of(&[Chosen])]
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Share of light that comes straight up from a surface under a lamp at this angle, against a white one.
    fn seen(m: &gnostic_reference::Matter, degrees: f64) -> [f64; 3] {
        let (s, c) = f64::to_radians(degrees).sin_cos();
        m.value([s, 0.0, c], [0.0, 0.0, 1.0], gnostic_reference::Shadowing::Joint)
            .map(|v| v * std::f64::consts::PI / c)
    }
    /// The darkest and the brightest of real boards, in green, once with the stray light of the camera left in and once
    /// with all of it taken off: `bench/E05/look/photographs.md`. Ours lies between them both times.
    #[test]
    fn mask_and_compound_are_as_bright_as_on_real_boards() {
        use gnostic_reference::matter::{Matter, fresnel_metal, kept_inside};
        use gnostic_reference::surface::{OVER_GLASS, THERE_AND_BACK, darkened};
        let all = crate::scene::matters();
        let Matter::Film { absorb, index, rough, own, .. } = all[Mask as usize] else { panic!("no film") };
        // The mask over wide copper and beside it, as `dress::film` lays it, with the light of its own pigment.
        let under = |below: [f64; 3], thick: f64| {
            let veil = absorb.map(|a| a * thick);
            let colour = [0, 1, 2].map(|k| below[k] + own[k] * ((THERE_AND_BACK * veil[k]).exp() - 1.0));
            Matter::Coated { colour, index, rough, veil }
        };
        let Matter::Conductor { eta, k, .. } = &all[Copper as usize] else { panic!("no metal") };
        let copper = [0, 1, 2].map(|c| fresnel_metal(1.0, eta[c], k[c]));
        let glass = darkened(OVER_GLASS, kept_inside(1.5), 0.18);
        let (copper, laminate) = (seen(&under(copper, 36e-6), 45.0), seen(&under(glass, 37e-6), 45.0));
        // Laminate looks bluer than copper under the same mask, and a narrow track, with less mask on it, yellower.
        let hue = |c: [f64; 3]| 120.0 + 60.0 * (c[2] - c[0]) / (c[1] - c[0].min(c[2]));
        let track = seen(&under([0, 1, 2].map(|c| fresnel_metal(1.0, eta[c], k[c])), 20.7e-6), 45.0);
        assert!((131.0..=164.0).contains(&hue(laminate)), "{}", hue(laminate));
        assert!((6.0..=80.0).contains(&(hue(laminate) - hue(track))), "{}", hue(track));
        let (copper, laminate) = (copper[1], laminate[1]);
        let within =
            |x: f64, boards: [[f64; 2]; 2]| boards.iter().all(|[low, high]| (*low..=*high).contains(&x));
        assert!(within(copper, [[0.132, 0.254], [0.117, 0.239]]), "{copper}");
        assert!(within(laminate, [[0.044, 0.132], [0.029, 0.116]]), "{laminate}");
        assert!(within(copper / laminate, [[1.48, 2.50], [1.55, 3.02]]), "{}", copper / laminate);
        for lamp in [30.0, 45.0] {
            let c = seen(&all[Case as usize], lamp);
            assert!(within(c[0], [[0.049, 0.122], [0.037, 0.111]]), "{c:?}");
            assert!(within(c[1], [[0.049, 0.127], [0.034, 0.112]]), "{c:?}");
            assert!(within(c[2], [[0.065, 0.147], [0.018, 0.100]]), "{c:?}");
        }
    }
    #[test]
    fn every_surface_has_a_source() {
        for m in 0..crate::scene::matters().len() as u32 {
            assert!(of(m, true).next().is_some(), "matter {m} has no card for electrons");
            // Parts of a memory cell are smaller than light can show.
            let small = (Channel as u32..=Tungsten as u32).contains(&m);
            assert!(small || of(m, false).next().is_some(), "matter {m} has no card");
        }
        for c in CARDS {
            assert!(!c.source.is_empty());
            assert!(c.level == Chosen || c.link.starts_with("https://"), "{} {}", c.surface, c.what);
        }
    }
}

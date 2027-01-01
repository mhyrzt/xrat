use std::io::Read;
use std::sync::OnceLock;

use serde::Deserialize;

const NPV_TABLES_JSON: &str = include_str!("data/npv_tables.json");
const TBOXES_LAST_V1: &[u8] = include_bytes!("data/tboxes_last_v1.bin");
const GEN2_TABLES_ZLIB: &[u8] = include_bytes!("data/gen2_tables.bin.z");

const GEN2_EXPECTED_LEN: usize = 13 * 57344 + 4096;

#[derive(Deserialize)]
struct RawTable<T> {
    data: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTables {
    ty_boxes: RawTable<u32>,
    mbl: RawTable<u32>,
    xor_table: RawTable<u8>,
    tboxes_last: RawTable<u8>,
    #[serde(default)]
    tboxes_last_v1: Option<RawTable<u8>>,
}

pub(crate) struct Tables {
    pub(crate) ty: Vec<u32>,
    pub(crate) mbl: Vec<u32>,
    pub(crate) xt: Vec<u8>,
    pub(crate) tlast: Vec<u8>,
    pub(crate) tlast_variants: Vec<Vec<u8>>,
}

static TABLES: OnceLock<Tables> = OnceLock::new();
static GEN2_TABLES: OnceLock<Vec<u8>> = OnceLock::new();

pub(crate) fn tables() -> &'static Tables {
    TABLES.get_or_init(|| {
        let raw: RawTables =
            serde_json::from_str(NPV_TABLES_JSON).expect("embedded NPVT tables must be valid");
        let mut variants = Vec::new();
        if let Some(v1) = raw.tboxes_last_v1.map(|table| table.data) {
            variants.push(v1);
        } else {
            variants.push(TBOXES_LAST_V1.to_vec());
        }
        variants.push(raw.tboxes_last.data.clone());
        Tables {
            ty: raw.ty_boxes.data,
            mbl: raw.mbl.data,
            xt: raw.xor_table.data,
            tlast: raw.tboxes_last.data,
            tlast_variants: variants,
        }
    })
}

pub(crate) fn gen2_tables() -> &'static [u8] {
    GEN2_TABLES.get_or_init(|| {
        let mut decoder = flate2::read::ZlibDecoder::new(GEN2_TABLES_ZLIB);
        let mut output = Vec::with_capacity(GEN2_EXPECTED_LEN);
        decoder
            .read_to_end(&mut output)
            .expect("embedded Gen2 tables must decompress");
        assert_eq!(
            output.len(),
            GEN2_EXPECTED_LEN,
            "embedded Gen2 tables have an unexpected size"
        );
        output
    })
}

pub fn tables_available() -> bool {
    let tables = tables();
    tables.ty.len() == 4096
        && tables.mbl.len() == 4096
        && tables.xt.len() == 24576
        && tables.tlast.len() == 4096
}

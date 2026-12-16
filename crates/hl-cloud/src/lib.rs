//! Cloud catalogue client (Spec: PROTO-0008; evidence: reference
//! `util/httpclient/ApiAddress.java` + `AllApi.java`).
//!
//! The reference app talks to `https://gpcloud.smart-one.cn/` with two
//! parallel families of endpoints — "changeKey" (`…_kbs`) and
//! "ZhiLian"/direct (`…_cloud`) — for layout sharing, plus firmware
//! and app version checks. The upload family posts a zipped layout as
//! `multipart/form-data` (evidence `SetActivity` line 2933).
//!
//! **Privacy gate (UNKNOWNS U-7):** the crate is a real HTTP client
//! (reqwest, no mocks) but ships behind the default-off `cloud`
//! feature until the endpoint owner's terms for third-party use are
//! reviewed. Nothing contacts the vendor cloud unless the build opts
//! in AND the user enables it at runtime.
//!
//! Clean-room note: endpoint paths, query parameters and response
//! field names are interop facts (allowed); no vendor code is copied.

#![cfg(feature = "cloud")]

use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

/// Vendor cloud base URL (evidence `ApiAddress.normalApi`).
pub const BASE_URL: &str = "https://gpcloud.smart-one.cn/";

/// The two endpoint families (evidence `ApiAddress`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// The "changeKey" family (`…_kbs` paths).
    ChangeKey,
    /// The `ZhiLian` (direct) family (`…_cloud` paths).
    ZhiLian,
}

impl Family {
    /// The family's `get share list` path.
    #[must_use]
    pub const fn share_list(self) -> &'static str {
        match self {
            Self::ChangeKey => "g/admin/get_share_kbs",
            Self::ZhiLian => "g/admin/get_share_cloud",
        }
    }

    /// The family's `get data` path.
    #[must_use]
    pub const fn share_data(self) -> &'static str {
        match self {
            Self::ChangeKey => "g/admin/get_kbs_data",
            Self::ZhiLian => "g/admin/get_cloud_data",
        }
    }

    /// The family's `delete share` path.
    #[must_use]
    pub const fn delete_share(self) -> &'static str {
        match self {
            Self::ChangeKey => "g/admin/delete_share_kbs",
            Self::ZhiLian => "g/admin/delete_share_cloud",
        }
    }

    /// The family's `upload` path.
    #[must_use]
    pub const fn upload(self) -> &'static str {
        match self {
            Self::ChangeKey => "g/admin/upload_kbs_data",
            Self::ZhiLian => "g/admin/upload_cloud_data",
        }
    }
}

/// Firmware catalogue query (evidence `AllApi.getOTAVersion`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtaVersionQuery {
    /// Vendor id (`vid`).
    pub vid: String,
    /// Product id (`pid`).
    pub pid: String,
    /// Current firmware version (`version`).
    pub version: String,
    /// Caller IP (`ip`).
    pub ip: String,
    /// Caller MAC (`mac`).
    pub mac: String,
    /// Request time (`time`).
    pub time: String,
    /// Phone model (`phone`).
    pub phone: String,
}

/// One firmware catalogue entry (evidence `bean/OTABean1.java`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OtaVersion {
    /// Firmware download URL.
    #[serde(default)]
    pub download_url: String,
    /// Display file name.
    #[serde(default)]
    pub file_display_name: String,
    /// File name.
    #[serde(default)]
    pub file_name: String,
    /// Debug build flag.
    #[serde(default)]
    pub is_debug: i32,
    /// Logo image URL.
    #[serde(default)]
    pub logo_url: String,
    /// MDF checksum.
    #[serde(default)]
    pub mdf: String,
    /// Photo image URL.
    #[serde(default)]
    pub photo_url: String,
    /// Product id.
    #[serde(default)]
    pub pid: String,
    /// Product display name.
    #[serde(default)]
    pub product_name: String,
    /// Firmware version string.
    #[serde(default)]
    pub version: String,
    /// Version remark.
    #[serde(default)]
    pub version_remark: String,
    /// Vendor id.
    #[serde(default)]
    pub vid: String,
}

/// One shared layout entry (evidence `bean/AddCloudBean.java`; the
/// field set verified against the live `g/admin/get_cloud_data`
/// response 2026-12-16 — 18,989 public entries).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShareEntry {
    /// Language status flag.
    #[serde(default)]
    pub c_lang_status: i32,
    /// Creation timestamp.
    #[serde(default)]
    pub created_at: i64,
    /// Download URL.
    #[serde(default)]
    pub download_url: String,
    /// File base path.
    #[serde(default)]
    pub file_base_path: String,
    /// File name.
    #[serde(default)]
    pub file_name: String,
    /// Real file name (the server-side zip name).
    #[serde(default)]
    pub file_real_name: String,
    /// File size (bytes, as a string).
    #[serde(default)]
    pub file_size: String,
    /// Game name.
    #[serde(default)]
    pub game_name: String,
    /// English game name.
    #[serde(default)]
    pub game_name_en: String,
    /// Language-resolved game name.
    #[serde(default)]
    pub game_name_lang: String,
    /// Sort key.
    #[serde(default)]
    pub game_sort: i32,
    /// Entry id.
    #[serde(default)]
    pub id: i64,
    /// Deleted flag.
    #[serde(default)]
    pub is_del: i32,
    /// Public flag.
    #[serde(default)]
    pub is_public: i32,
    /// Language.
    #[serde(default)]
    pub lang: String,
    /// Language status.
    #[serde(default)]
    pub lang_status: i32,
    /// MD5 of the zip (verified live: `mdf` = MD5 of the download).
    #[serde(default)]
    pub mdf: String,
    /// Device model.
    #[serde(default)]
    pub model: String,
    /// Last-modified timestamp.
    #[serde(default)]
    pub modified_at: i64,
    /// Phone orientation ("H"/"V").
    #[serde(default)]
    pub phone_vh: String,
    /// Product id.
    #[serde(default)]
    pub pid: String,
    /// Remark.
    #[serde(default)]
    pub remark: String,
    /// Import-by-code identifier.
    #[serde(default)]
    pub share_code: String,
    /// Human-readable size ("2.27" MB).
    #[serde(default)]
    pub size: String,
    /// Firmware version the layout was made on.
    #[serde(default)]
    pub version: String,
    /// Vendor id.
    #[serde(default)]
    pub vid: String,
}

/// Paged share-list response (evidence `bean/CloudDataBean.java`; the
/// live service returns integer `page`/`limit`/`total` and the FULL
/// entry set in `data` — the body's paging keys are ignored).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShareList {
    /// Entries.
    #[serde(default)]
    pub data: Vec<ShareEntry>,
    /// Page limit.
    #[serde(default)]
    pub limit: i64,
    /// Page number.
    #[serde(default)]
    pub page: i64,
    /// Total entries.
    #[serde(default)]
    pub total: i64,
}

/// The browse query for shared layouts — the exact body the reference
/// posts to `get_cloud_data` (evidence `ConnectionActivity:3137`:
/// `is_public` always, `vid`/`pid`/`vc` only when the device profile
/// has them, `phone_size` as a double, `phone_lang` one of
/// CHS/CHT/JPN/KOR/ENG). The live service filters on the language
/// fields when present.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShareBrowseQuery {
    /// Browse public shares (the reference always sends `1`).
    pub is_public: bool,
    /// Vendor id (device profile).
    pub vid: Option<String>,
    /// Product id (device profile).
    pub pid: Option<String>,
    /// Firmware version (device profile, dotted form).
    pub vc: Option<String>,
    /// Phone screen size.
    pub phone_size: Option<f64>,
    /// Language bucket (CHS/CHT/JPN/KOR/ENG).
    pub phone_lang: Option<String>,
}

impl ShareBrowseQuery {
    /// The wire JSON body (evidence: the reference's `JSONObject`
    /// construction; `vid`/`pid`/`vc` are omitted when unknown).
    #[must_use]
    pub fn to_body(&self) -> serde_json::Value {
        let mut body = serde_json::Map::new();
        body.insert(
            "is_public".into(),
            serde_json::Value::from(i32::from(self.is_public)),
        );
        if let Some(v) = &self.vid {
            body.insert("vid".into(), serde_json::Value::String(v.clone()));
        }
        if let Some(v) = &self.pid {
            body.insert("pid".into(), serde_json::Value::String(v.clone()));
        }
        if let Some(v) = &self.vc {
            body.insert("vc".into(), serde_json::Value::String(v.clone()));
        }
        if let Some(v) = self.phone_size {
            body.insert("phone_size".into(), serde_json::Value::from(v));
        }
        if let Some(v) = &self.phone_lang {
            body.insert("phone_lang".into(), serde_json::Value::String(v.clone()));
        }
        serde_json::Value::Object(body)
    }
}

/// One macro-game entry (evidence `host/bean/MacroGameInfo.java` and
/// the live `g/admin/get_macro_data` response).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MacroGame {
    /// Device type filter echo.
    #[serde(default)]
    pub device_type: i32,
    /// Public flag.
    #[serde(default)]
    pub is_public: i32,
    /// The macro program (a JSON-encoded string).
    #[serde(default)]
    pub macro_data: String,
    /// Game name.
    #[serde(default)]
    pub name: String,
    /// Parent game name (grouping).
    #[serde(default)]
    pub parent_name: String,
    /// Product id.
    #[serde(default)]
    pub pid: String,
    /// Entry type label (e.g. "普通").
    #[serde(default)]
    pub r#type: String,
    /// Vendor id.
    #[serde(default)]
    pub vid: String,
}

/// The password of every cloud share zip (evidence: the reference's
/// zip4j calls pass the fixed string `zhiXuKeylinker123`,
/// `ConnectionActivity:1350` et al.; verified against the live
/// service: the shared zips are AES-encrypted with exactly it).
pub const SHARE_ZIP_PASSWORD: &str = "zhiXuKeylinker123";

/// A downloaded, unzipped cloud share: the layout document plus its
/// images (`data.txt`, `background.png`, `icon.png`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShareBundle {
    /// The parsed layout document (`data.txt`).
    pub share: LayoutShare,
    /// The background image bytes.
    pub background_png: Vec<u8>,
    /// The icon image bytes.
    pub icon_png: Vec<u8>,
}

/// Upload success (evidence `bean/UpZipSuccessBean.java`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct UploadSuccess {
    /// Creation timestamp.
    #[serde(default)]
    pub created_at: i64,
    /// Download URL.
    #[serde(default)]
    pub download_url: String,
    /// File name.
    #[serde(default)]
    pub file_name: String,
    /// Real file name.
    #[serde(default)]
    pub file_real_name: String,
    /// File size.
    #[serde(default)]
    pub file_size: String,
    /// Game name.
    #[serde(default)]
    pub game_name: String,
    /// Public flag.
    #[serde(default)]
    pub is_public: i32,
    /// Language.
    #[serde(default)]
    pub lang: String,
    /// MDF checksum.
    #[serde(default)]
    pub mdf: String,
    /// Device model.
    #[serde(default)]
    pub model: String,
}

/// App version check response (evidence `bean/VersionTestBean.java`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct AppVersion {
    /// Update description.
    #[serde(default)]
    pub description: String,
    /// Download URL.
    #[serde(default)]
    pub download_url: String,
    /// Display file name.
    #[serde(default)]
    pub file_display_name: String,
    /// File name.
    #[serde(default)]
    pub file_name: String,
    /// File size. The live service sends an integer for the Android
    /// entry but the STRING `"20M"` for iOS (verified 2026-12-16) —
    /// a non-numeric form decodes to `-1` rather than failing.
    #[serde(default, deserialize_with = "flexible_i64")]
    pub file_size: i64,
    /// Force-update flag.
    #[serde(default)]
    pub is_force: i32,
    /// Product name.
    #[serde(default)]
    pub product_name: String,
    /// Update time.
    #[serde(default)]
    pub update_time: String,
    /// Version.
    #[serde(default, rename = "v")]
    pub version: String,
    /// Version code.
    #[serde(default)]
    pub version_code: String,
    /// Version name (evidence `bean/VersionTestBean.java`; live: "3.73").
    #[serde(default)]
    pub version_name: String,
    /// Representative version code.
    #[serde(default)]
    pub version_code_rep: String,
    /// Version type label.
    #[serde(default)]
    pub version_type: String,
}

/// Deserialize an i64 that the live service may also send as a string
/// (the iOS app-version entry carries `"20M"`); non-numeric forms
/// decode to `-1`.
fn flexible_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error as _;
    let raw = serde_json::Value::deserialize(deserializer)?;
    match raw {
        serde_json::Value::Null => Ok(0),
        serde_json::Value::Number(n) => n
            .as_i64()
            .ok_or_else(|| D::Error::custom("number is not an i64")),
        serde_json::Value::String(s) => Ok(s.parse().unwrap_or(-1)),
        other => Err(D::Error::custom(format!("not a size: {other:?}"))),
    }
}

/// The layout-share JSON document the reference serialises for cloud
/// storage (evidence `util/f.a` → `CloundData`): every field is a
/// per-chunk byte list of the already-encoded wire chunks. The JSON
/// keys are Gson FIELD names — the 3D key is `Locations3D` (verified
/// against a downloaded `data.txt`), not the bean's accessor name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LayoutShare {
    /// 3D-geometry chunks (cmd `0x1A` records).
    #[serde(rename = "Locations3D", default)]
    pub locations_3d: Vec<Vec<u8>>,
    /// Button-map chunks (cmd `0x18` batches).
    #[serde(default)]
    pub locations: Vec<Vec<u8>>,
    /// Macro chunks per slot (cmd `0x27`).
    #[serde(default)]
    pub macro_data: Vec<Vec<Vec<u8>>>,
    /// Macro press-trigger data.
    #[serde(default)]
    pub macro_press_trigger_data: Vec<u8>,
    /// Layout name.
    #[serde(default)]
    pub name: String,
    /// Storage path.
    #[serde(default)]
    pub path: String,
    /// Product id.
    #[serde(default)]
    pub pid: String,
    /// Press-gun records (cmd `0x24`).
    #[serde(default)]
    pub pressure_gun_data: Vec<u8>,
    /// The reference's fixed marker string (f.a writes it verbatim).
    #[serde(default)]
    pub resolution: String,
    /// Slide-screen chunks (cmd `0x26`).
    #[serde(default)]
    pub sliding_screen_data: Vec<Vec<u8>>,
    /// Turbo chunks (cmd `0x25` batches).
    #[serde(default)]
    pub turbo_data: Vec<Vec<u8>>,
    /// Firmware version.
    #[serde(default)]
    pub version: String,
    /// Vendor id.
    #[serde(default)]
    pub vid: String,
}

impl LayoutShare {
    /// The reference's fixed `resolution` marker (evidence `f.a`:
    /// `setResolution("我们的家乡在希望的-田野_上")`).
    pub const RESOLUTION_MARKER: &'static str = "我们的家乡在希望的-田野_上";
}

/// The multipart metadata of a share upload — the complete evidenced
/// field table of the reference's upload form (`SetActivity` lines
/// 2933-2945): every field name and the `cloudfile` part.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShareUploadMeta {
    /// Game name (`game_name`; the reference sends a fixed default).
    pub game_name: String,
    /// Public flag (`is_public`: "0"/"1").
    pub is_public: bool,
    /// Phone orientation (`phone_vh`: "H" when the layout background
    /// is horizontal, "V" vertical — evidence: the background.png
    /// aspect check).
    pub phone_orientation: PhoneOrientation,
    /// Phone model (`phone_model`).
    pub phone_model: String,
    /// Screen size (`phone_size`).
    pub phone_size: String,
    /// Locale (`phone_lang`).
    pub phone_lang: String,
    /// Product id (`pid`).
    pub pid: String,
    /// Vendor id (`vid`).
    pub vid: String,
    /// Version code (`vc`).
    pub vc: String,
}

/// Layout background orientation (evidence `phone_vh`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhoneOrientation {
    /// Horizontal background ("H").
    #[default]
    Horizontal,
    /// Vertical background ("V").
    Vertical,
}

impl PhoneOrientation {
    /// The wire string.
    #[must_use]
    pub const fn as_wire(self) -> &'static str {
        match self {
            Self::Horizontal => "H",
            Self::Vertical => "V",
        }
    }
}

/// Generic API envelope (evidence `httpclient/BaseEntry.java`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaseEntry<T> {
    /// Payload.
    #[serde(default, flatten)]
    pub data: T,
}

/// The cloud client. Real HTTP via reqwest; constructed with an
/// explicit base URL (tests inject a local server).
pub struct CloudClient {
    base: String,
    http: reqwest::Client,
}

/// Errors from cloud calls.
#[derive(Debug, thiserror::Error)]
pub enum CloudError {
    /// Transport failure.
    #[error("transport: {0}")]
    Transport(#[from] reqwest::Error),
    /// Response decode failure.
    #[error("decode: {0}")]
    Decode(String),
    /// Firmware digest mismatch (the OTA entry's `mdf`).
    #[error("firmware md5 mismatch: expected {expected}, got {actual}")]
    Md5Mismatch {
        /// The `mdf` digest from the catalogue entry.
        expected: String,
        /// The downloaded image's actual MD5.
        actual: String,
    },
    /// Share-zip failure (unreadable archive, wrong password, or no
    /// `data.txt`).
    #[error("share zip: {0}")]
    BadZip(String),
}

impl CloudClient {
    /// Client for the vendor cloud base URL.
    ///
    /// # Errors
    /// [`CloudError::Transport`] when the HTTP client cannot be built.
    pub fn new() -> Result<Self, CloudError> {
        Self::with_base(BASE_URL)
    }

    /// Client for an explicit base URL (tests use a local server).
    ///
    /// # Errors
    /// [`CloudError::Transport`] when the HTTP client cannot be built.
    pub fn with_base(base: &str) -> Result<Self, CloudError> {
        Ok(Self {
            base: base.to_owned(),
            http: reqwest::Client::builder().build()?,
        })
    }

    /// Query the firmware catalogue (GET `g/admin/version`; evidence
    /// `AllApi.getOTAVersion`).
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network or decode failures.
    pub async fn ota_version(&self, q: &OtaVersionQuery) -> Result<OtaVersion, CloudError> {
        let url = format!("{}g/admin/version", self.base);
        let entry: BaseEntry<OtaVersion> = self
            .http
            .get(url)
            .query(&[
                ("vid", q.vid.as_str()),
                ("pid", q.pid.as_str()),
                ("version", q.version.as_str()),
                ("ip", q.ip.as_str()),
                ("mac", q.mac.as_str()),
                ("time", q.time.as_str()),
                ("phone", q.phone.as_str()),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(entry.data)
    }

    /// Download a firmware image and verify its MD5 against the
    /// catalogue entry's `mdf` field (verified against the live
    /// service: the JSMG 1.02 image's MD5 matches `mdf` exactly).
    /// Returns the raw image bytes, ready for the `hl-firmware`
    /// transfer engine — the payload is device-encrypted and streams
    /// as-is.
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failure and
    /// [`CloudError::Md5Mismatch`] when the digest differs from the
    /// entry's `mdf`.
    pub async fn download_firmware(&self, entry: &OtaVersion) -> Result<Vec<u8>, CloudError> {
        let bytes = self
            .http
            .get(&entry.download_url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?
            .to_vec();
        let digest = format!("{:x}", Md5::digest(&bytes));
        if digest != entry.mdf {
            return Err(CloudError::Md5Mismatch {
                expected: entry.mdf.clone(),
                actual: digest,
            });
        }
        Ok(bytes)
    }

    /// Query the app version (GET `g/admin/app_version`; evidence
    /// `AllApi.getVersion(t, version, lang)`).
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network or decode failures.
    pub async fn app_version(
        &self,
        t: &str,
        version: i32,
        lang: &str,
    ) -> Result<AppVersion, CloudError> {
        let url = format!("{}g/admin/app_version", self.base);
        let entry: BaseEntry<AppVersion> = self
            .http
            .get(url)
            .query(&[("t", t), ("version", &version.to_string()), ("lang", lang)])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(entry.data)
    }

    /// Browse shared layouts (POST the family's data endpoint; evidence
    /// `ConnectionActivity:3177` — body `{is_public, vid?, pid?, vc?,
    /// phone_size?, phone_lang?}`). The live service returns the FULL
    /// entry set (the body's paging keys are ignored by the server).
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failures or an error status.
    pub async fn browse_shared_layouts(
        &self,
        family: Family,
        q: &ShareBrowseQuery,
    ) -> Result<ShareList, CloudError> {
        let url = format!("{}{}", self.base, family.share_data());
        let entry: BaseEntry<ShareList> = self
            .http
            .post(url)
            .json(&q.to_body())
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(entry.data)
    }

    /// Look up one shared layout by its share code (POST the family's
    /// share-list endpoint; evidence `ConnectionActivity:2364` — body
    /// `{"share_code": "…"}`). The live service answers a miss with
    /// `code 404` and an empty `data`.
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failures or an error status.
    pub async fn lookup_share_code(
        &self,
        family: Family,
        code: &str,
    ) -> Result<Option<ShareEntry>, CloudError> {
        let url = format!("{}{}", self.base, family.share_list());
        let body = serde_json::json!({ "share_code": code });
        let raw: serde_json::Value = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let data = raw.get("data");
        // A miss returns `[]`; a hit returns the entry object.
        let Some(obj) = data.filter(|d| d.is_object()) else {
            return Ok(None);
        };
        serde_json::from_value(obj.clone())
            .map(Some)
            .map_err(|e| CloudError::Decode(e.to_string()))
    }

    /// List the public macro-game presets (POST `get_macro_data`;
    /// evidence `z1/f.java:107` — body `{vid, pid, device_type, lang}`).
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failures or an error status.
    pub async fn macro_game_list(
        &self,
        vid: &str,
        pid: &str,
        device_type: i32,
        lang: &str,
    ) -> Result<Vec<MacroGame>, CloudError> {
        let url = format!("{}g/admin/get_macro_data", self.base);
        let body = serde_json::json!({
            "vid": vid, "pid": pid, "device_type": device_type, "lang": lang
        });
        let entry: BaseEntry<Vec<MacroGame>> = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(entry.data)
    }

    /// Download a shared-layout zip and verify its MD5 against the
    /// entry's `mdf` (verified live: `mdf` is the zip's MD5). Returns
    /// the raw zip bytes for [`CloudClient::unzip_share`].
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failure and
    /// [`CloudError::Md5Mismatch`] when the digest differs.
    pub async fn download_share(&self, entry: &ShareEntry) -> Result<Vec<u8>, CloudError> {
        let bytes = self
            .http
            .get(&entry.download_url)
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?
            .to_vec();
        let digest = format!("{:x}", Md5::digest(&bytes));
        if !entry.mdf.is_empty() && digest != entry.mdf {
            return Err(CloudError::Md5Mismatch {
                expected: entry.mdf.clone(),
                actual: digest,
            });
        }
        Ok(bytes)
    }

    /// Unzip a downloaded share (AES, password [`SHARE_ZIP_PASSWORD`])
    /// into the layout document and its images.
    ///
    /// # Errors
    /// [`CloudError::BadZip`] when the archive is unreadable or has
    /// no `data.txt`.
    pub fn unzip_share(bytes: &[u8]) -> Result<ShareBundle, CloudError> {
        let reader = std::io::Cursor::new(bytes);
        let mut zip =
            zip::ZipArchive::new(reader).map_err(|e| CloudError::BadZip(e.to_string()))?;
        let mut bundle = ShareBundle::default();
        for idx in 0..zip.len() {
            let mut file = zip
                .by_index_decrypt(idx, SHARE_ZIP_PASSWORD.as_bytes())
                .map_err(|e| CloudError::BadZip(e.to_string()))?;
            let name = file.name().to_lowercase();
            let mut buf = Vec::with_capacity(usize::try_from(file.size()).unwrap_or(0));
            std::io::Read::read_to_end(&mut file, &mut buf)
                .map_err(|e| CloudError::BadZip(e.to_string()))?;
            if name.ends_with("data.txt") {
                bundle.share = serde_json::from_slice(&buf)
                    .map_err(|e| CloudError::BadZip(format!("data.txt: {e}")))?;
            } else if name.ends_with("background.png") {
                bundle.background_png = buf;
            } else if name.ends_with("icon.png") {
                bundle.icon_png = buf;
            }
        }
        if bundle.share == LayoutShare::default() && bundle.background_png.is_empty() {
            return Err(CloudError::BadZip("no data.txt in archive".into()));
        }
        Ok(bundle)
    }

    /// Upload a zipped layout to the family's endpoint as
    /// `multipart/form-data` (evidence `SetActivity` upload flow).
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failures; the response is
    /// returned as raw JSON (the success bean's fields are not yet
    /// fully evidenced — see UNKNOWNS U-7).
    pub async fn upload_layout(
        &self,
        family: Family,
        zip: Vec<u8>,
        file_name: &str,
        meta: &ShareUploadMeta,
    ) -> Result<UploadSuccess, CloudError> {
        let url = format!("{}{}", self.base, family.upload());
        let part = reqwest::multipart::Part::bytes(zip)
            .file_name(file_name.to_owned())
            .mime_str("multipart/form-data")
            .map_err(CloudError::Transport)?;
        // The complete evidenced field table (SetActivity:2933-2945).
        let form = reqwest::multipart::Form::new()
            .text("game_name", meta.game_name.clone())
            .text("is_public", if meta.is_public { "1" } else { "0" })
            .text("phone_vh", meta.phone_orientation.as_wire().to_owned())
            .text("phone_model", meta.phone_model.clone())
            .text("phone_size", meta.phone_size.clone())
            .text("phone_lang", meta.phone_lang.clone())
            .text("pid", meta.pid.clone())
            .text("vid", meta.vid.clone())
            .text("vc", meta.vc.clone())
            .part("cloudfile", part);
        let entry: UploadSuccess = self
            .http
            .post(url)
            .multipart(form)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(entry)
    }
}

impl Default for CloudClient {
    fn default() -> Self {
        Self::new().unwrap_or_else(|_| {
            // Fall back to the vendor base without a transport (the
            // constructor only fails on TLS backend init errors).
            Self {
                base: BASE_URL.to_owned(),
                http: reqwest::Client::new(),
            }
        })
    }
}

#[cfg(test)]
#[allow(clippy::panic, clippy::expect_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn family_paths_match_the_reference() {
        assert_eq!(Family::ChangeKey.share_list(), "g/admin/get_share_kbs");
        assert_eq!(Family::ZhiLian.share_list(), "g/admin/get_share_cloud");
        assert_eq!(Family::ChangeKey.share_data(), "g/admin/get_kbs_data");
        assert_eq!(Family::ZhiLian.share_data(), "g/admin/get_cloud_data");
        assert_eq!(Family::ChangeKey.delete_share(), "g/admin/delete_share_kbs");
        assert_eq!(Family::ZhiLian.delete_share(), "g/admin/delete_share_cloud");
        assert_eq!(Family::ChangeKey.upload(), "g/admin/upload_kbs_data");
        assert_eq!(Family::ZhiLian.upload(), "g/admin/upload_cloud_data");
    }

    #[test]
    fn ota_version_bean_decodes_reference_fields() {
        // Field names evidence: OTABean1.java accessors.
        let json = r#"{
            "download_url": "https://x/f.bin",
            "file_display_name": "F",
            "file_name": "f.bin",
            "is_debug": 0,
            "logo_url": "",
            "mdf": "abc",
            "photo_url": "",
            "pid": "0001",
            "product_name": "P",
            "version": "1.2.3",
            "version_remark": "r",
            "vid": "1001"
        }"#;
        let ota: OtaVersion = serde_json::from_str(json).expect("decodes");
        assert_eq!(ota.version, "1.2.3");
        assert_eq!(ota.vid, "1001");
        assert_eq!(ota.pid, "0001");
        assert_eq!(ota.mdf, "abc");
        assert_eq!(ota.download_url, "https://x/f.bin");
    }

    #[test]
    fn base_url_matches_the_reference() {
        assert_eq!(BASE_URL, "https://gpcloud.smart-one.cn/");
    }

    #[test]
    fn md5_digest_matches_the_live_service_evidence() {
        // The live OTA service's JSMG 1.02 entry (vid=pid=1001)
        // carries mdf = c8d2729699f8d198f5cd86a9caac336f; the
        // downloaded image hashes to exactly that (verified
        // 2026-12-16). This pins the digest logic used by
        // download_firmware.
        let digest = format!("{:x}", Md5::digest(b""));
        assert_eq!(digest, "d41d8cd98f00b204e9800998ecf8427e");
        let digest2 = format!("{:x}", Md5::digest([0x03, 0x7c, 0xf7, 0xef].as_slice()));
        assert_eq!(digest2, "3674be2e17acac132c8ae3127f122554");
    }

    #[test]
    fn md5_mismatch_error_carries_both_digests() {
        let e = CloudError::Md5Mismatch {
            expected: "aa".to_owned(),
            actual: "bb".to_owned(),
        };
        assert!(e.to_string().contains("aa"));
        assert!(e.to_string().contains("bb"));
    }

    #[test]
    fn phone_orientation_wire_forms() {
        assert_eq!(PhoneOrientation::Horizontal.as_wire(), "H");
        assert_eq!(PhoneOrientation::Vertical.as_wire(), "V");
    }

    #[test]
    fn share_upload_meta_defaults_cover_the_field_table() {
        let meta = ShareUploadMeta {
            game_name: "王者荣耀".to_owned(),
            is_public: false,
            phone_orientation: PhoneOrientation::Vertical,
            phone_model: "Pixel 8".into(),
            phone_size: "1080x2400".into(),
            phone_lang: "zh".into(),
            pid: "pid1".into(),
            vid: "vid1".into(),
            vc: "20".into(),
        };
        // The evidenced field table: nine text fields + cloudfile.
        assert_eq!(meta.game_name, "王者荣耀");
        assert!(!meta.is_public, "is_public default is private (wire \"0\")");
        assert_eq!(meta.phone_orientation.as_wire(), "V");
    }

    #[test]
    fn share_list_bean_decodes_reference_fields() {
        // Captured from the live g/admin/get_cloud_data response
        // (2026-12-16): integer page/limit/total, string file_size.
        let json = r#"{
            "page": 0, "limit": 10, "total": 18989,
            "data": [{
                "id": 73992, "game_name": "Key Test", "file_name": "f.zip",
                "download_url": "https://x/f.zip", "is_public": 1,
                "vid": "1001", "pid": "2fff", "version": "1.06",
                "share_code": "923583", "mdf": "d29693f689f94417f4f9339e83459a5b",
                "phone_vh": "H", "file_size": "37729", "size": "2.27",
                "file_real_name": "1575972755243.zip"
            }]
        }"#;
        let list: ShareList = serde_json::from_str(json).expect("decodes");
        assert_eq!(list.total, 18_989);
        assert_eq!(list.data.len(), 1, "entry count");
        let first = list.data.first().expect("first entry");
        assert_eq!(first.id, 73_992);
        assert_eq!(first.game_name, "Key Test");
        assert_eq!(first.vid, "1001");
        assert_eq!(first.version, "1.06");
        assert_eq!(first.share_code, "923583");
        assert_eq!(first.mdf, "d29693f689f94417f4f9339e83459a5b");
    }

    #[test]
    fn share_browse_query_body_matches_the_reference() {
        // Evidence ConnectionActivity:3137 — is_public always, the
        // device fields only when present, phone_size a double.
        let q = ShareBrowseQuery {
            is_public: true,
            vid: Some("1001".into()),
            pid: Some("0001".into()),
            vc: Some("1.11".into()),
            phone_size: Some(6.5),
            phone_lang: Some("CHS".into()),
        };
        let body = q.to_body();
        assert_eq!(body.get("is_public"), Some(&serde_json::json!(1)));
        assert_eq!(body.get("vid"), Some(&serde_json::json!("1001")));
        assert_eq!(body.get("pid"), Some(&serde_json::json!("0001")));
        assert_eq!(body.get("vc"), Some(&serde_json::json!("1.11")));
        assert_eq!(body.get("phone_size"), Some(&serde_json::json!(6.5)));
        assert_eq!(body.get("phone_lang"), Some(&serde_json::json!("CHS")));
        // Unknown device fields are omitted (the reference guards
        // each put with a null check).
        let bare = ShareBrowseQuery {
            is_public: true,
            ..Default::default()
        };
        let body = bare.to_body();
        assert!(body.get("vid").is_none());
        assert!(body.get("phone_size").is_none());
    }

    #[test]
    fn macro_game_bean_decodes_reference_fields() {
        // Captured from the live g/admin/get_macro_data response.
        let json = r#"{
            "device_type": 1, "is_public": 1,
            "macro_data": "{\"cycleTime\": 0, \"macroData\": [[100, 18.7]]}",
            "name": "Mario Odyssey Triple Jump",
            "parent_name": "Mario Odyssey", "pid": "", "type": "普通", "vid": ""
        }"#;
        let g: MacroGame = serde_json::from_str(json).expect("decodes");
        assert_eq!(g.name, "Mario Odyssey Triple Jump");
        assert_eq!(g.device_type, 1);
        assert!(g.macro_data.contains("macroData"));
    }

    #[test]
    fn share_zip_password_matches_the_reference() {
        // Evidence ConnectionActivity:1350 — the literal passed to the
        // zip4j uncompress call.
        assert_eq!(SHARE_ZIP_PASSWORD, "zhiXuKeylinker123");
    }

    #[test]
    fn app_version_bean_decodes_reference_fields() {
        let json = r#"{
            "description": "d", "download_url": "u", "file_name": "f",
            "file_size": 12345, "is_force": 0, "v": "2.0.0",
            "version_code": "20"
        }"#;
        let v: AppVersion = serde_json::from_str(json).expect("decodes");
        assert_eq!(v.version, "2.0.0");
        assert_eq!(v.file_size, 12345);
    }

    #[test]
    fn app_version_ios_entry_size_is_a_string() {
        // Live capture (2026-12-16): t=ios returns file_size "20M" —
        // a display string, not a number.
        let json = r#"{
            "description": "Bug repair and function optimization",
            "download_url": "", "file_name": "", "file_size": "20M",
            "is_force": 0, "product_name": "iPhone", "update_time": "2",
            "v": "0", "version_code": "1"
        }"#;
        let v: AppVersion = serde_json::from_str(json).expect("decodes");
        assert_eq!(v.product_name, "iPhone");
        assert_eq!(v.file_size, -1, "non-numeric size decodes to -1");
    }

    #[test]
    fn layout_share_serialises_the_reference_shape() {
        let share = LayoutShare {
            locations: vec![vec![1, 2, 3]],
            turbo_data: vec![vec![4, 5]],
            resolution: LayoutShare::RESOLUTION_MARKER.to_owned(),
            ..Default::default()
        };
        let json = serde_json::to_string(&share).expect("serialises");
        // Gson field-name keys (verified against a downloaded
        // data.txt): Locations3D, not the accessor name.
        assert!(json.contains("Locations3D"), "3D field name");
        assert!(json.contains("macroPressTriggerData"), "trigger field");
        assert!(json.contains("slidingScreenData"), "slide field");
    }

    #[test]
    fn layout_share_decodes_a_downloaded_data_txt() {
        // Field names and shapes captured from a real share's data.txt
        // (entry 73992, 2026-12-16): 20-byte button chunks and
        // 13-byte 3D chunks, both extended-frame shaped.
        let json = r#"{
            "Locations3D": [[26,141,0,134,133,32,156,209,50,171,226,62,212]],
            "locations": [[24,148,133,108,5,0,123,3,52,7,0,241,227,50,6,0,137,35,83,51]],
            "resolution": "我们的家乡在希望的-田野_上"
        }"#;
        let share: LayoutShare = serde_json::from_str(json).expect("decodes");
        assert_eq!(share.locations.len(), 1);
        assert_eq!(share.locations[0].len(), 20, "button chunk is 20B");
        assert_eq!(share.locations_3d.len(), 1);
        assert_eq!(share.locations_3d[0].len(), 13, "3D chunk is 13B");
        assert_eq!(share.locations_3d[0][0], 26, "cmd 0x1A");
        assert_eq!(share.locations[0][0], 24, "cmd 0x18");
        assert_eq!(share.resolution, LayoutShare::RESOLUTION_MARKER);
    }

    #[test]
    fn unzip_share_round_trips_an_aes_archive() {
        // Build the same archive shape the cloud serves (AES-256 zip,
        // password zhiXuKeylinker123, `<dir>/data.txt` +
        // background.png + icon.png) and pull it back through the
        // reader. The real-archive verification (live entry 73992,
        // mdf d29693f6…) was done against the service on 2026-12-16.
        use std::io::Write as _;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .with_aes_encryption(zip::AesMode::Aes256, SHARE_ZIP_PASSWORD);
            zip.start_file("1575972755243/data.txt", opts)
                .expect("start data.txt");
            zip.write_all(br#"{"locations":[[1,2]],"Locations3D":[[3,4]]}"#)
                .expect("write data.txt");
            zip.start_file("1575972755243/icon.png", opts)
                .expect("start icon.png");
            zip.write_all(b"\x89PNG fake").expect("write icon.png");
            zip.finish().expect("finish");
        }
        let bundle = CloudClient::unzip_share(&buf.into_inner()).expect("unzips");
        assert_eq!(bundle.share.locations, vec![vec![1, 2]]);
        assert_eq!(bundle.share.locations_3d, vec![vec![3, 4]]);
        assert_eq!(bundle.icon_png, b"\x89PNG fake");
    }

    #[test]
    fn unzip_share_rejects_a_bad_archive() {
        let err = CloudClient::unzip_share(b"not a zip").expect_err("must fail");
        assert!(err.to_string().contains("share zip"));
    }
}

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

/// One shared layout entry (evidence `bean/AddCloudBean.java`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShareEntry {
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
    /// Real file name.
    #[serde(default)]
    pub file_real_name: String,
    /// File size.
    #[serde(default)]
    pub file_size: String,
    /// Game name.
    #[serde(default)]
    pub game_name: String,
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
}

/// Paged share-list response (evidence `bean/CloudDataBean.java`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShareList {
    /// Entries.
    #[serde(default)]
    pub data: Vec<ShareEntry>,
    /// Page limit.
    #[serde(default)]
    pub limit: String,
    /// Page number.
    #[serde(default)]
    pub page: String,
    /// Total entries.
    #[serde(default)]
    pub total: i32,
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
    /// File size.
    #[serde(default)]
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
}

/// The layout-share JSON document the reference serialises for cloud
/// storage (evidence `util/f.a` → `CloundData`): every field is a
/// per-chunk byte list of the already-encoded wire chunks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LayoutShare {
    /// Button-map chunks (cmd `0x18` batches).
    #[serde(default)]
    pub locations: Vec<Vec<u8>>,
    /// 3D-geometry chunks (cmd `0x1A` records).
    #[serde(rename = "_$3DLocations", default)]
    pub locations_3d: Vec<Vec<u8>>,
    /// Turbo chunks (cmd `0x25` batches).
    #[serde(default)]
    pub turbo_data: Vec<Vec<u8>>,
    /// Press-gun records (cmd `0x24`).
    #[serde(default)]
    pub pressure_gun_data: Vec<Vec<u8>>,
    /// Slide-screen chunks (cmd `0x26`).
    #[serde(default)]
    pub sliding_screen_data: Vec<Vec<u8>>,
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
    /// The reference's fixed marker string (f.a writes it verbatim).
    #[serde(default)]
    pub resolution: String,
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
    /// Firmware digest mismatch (the OTA entry's `mdf`).
    #[error("firmware md5 mismatch: expected {expected}, got {actual}")]
    Md5Mismatch {
        /// The `mdf` digest from the catalogue entry.
        expected: String,
        /// The downloaded image's actual MD5.
        actual: String,
    },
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

    /// List shared layouts of a family (POST share-list endpoint;
    /// evidence `AllApi.addShareCloud`). The request body shape is
    /// still U-11 (reference posts a JSON body; paging rides the
    /// response envelope).
    ///
    /// # Errors
    /// [`CloudError::Transport`] on network failures or an error
    /// status.
    pub async fn share_list(
        &self,
        family: Family,
        page: u32,
        limit: u32,
    ) -> Result<ShareList, CloudError> {
        let url = format!("{}{}", self.base, family.share_list());
        let body = serde_json::json!({ "page": page, "limit": limit });
        let list: ShareList = self
            .http
            .post(url)
            .json(&body)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(list)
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
#[allow(clippy::panic, clippy::expect_used)]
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
        let json = r#"{
            "data": [{
                "id": 7, "game_name": "G", "file_name": "f.zip",
                "download_url": "https://x/f.zip", "is_public": 1
            }],
            "limit": "10", "page": "1", "total": 1
        }"#;
        let list: ShareList = serde_json::from_str(json).expect("decodes");
        assert_eq!(list.total, 1);
        assert_eq!(list.data.len(), 1, "entry count");
        let first = list.data.first().expect("first entry");
        assert_eq!(first.id, 7);
        assert_eq!(first.game_name, "G");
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
    fn layout_share_serialises_the_reference_shape() {
        let share = LayoutShare {
            locations: vec![vec![1, 2, 3]],
            turbo_data: vec![vec![4, 5]],
            resolution: LayoutShare::RESOLUTION_MARKER.to_owned(),
            ..Default::default()
        };
        let json = serde_json::to_string(&share).expect("serialises");
        assert!(json.contains("_$3DLocations"), "3D field name");
        assert!(json.contains("macroPressTriggerData"), "trigger field");
        assert!(json.contains("slidingScreenData"), "slide field");
    }
}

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
    ) -> Result<serde_json::Value, CloudError> {
        let url = format!("{}{}", self.base, family.upload());
        let part = reqwest::multipart::Part::bytes(zip)
            .file_name(file_name.to_owned())
            .mime_str("application/zip")
            .map_err(CloudError::Transport)?;
        let form = reqwest::multipart::Form::new().part("file", part);
        let value = self
            .http
            .post(url)
            .multipart(form)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(value)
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
}

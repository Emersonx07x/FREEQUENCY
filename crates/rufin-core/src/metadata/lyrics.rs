use super::{EditDestination, EditSession, MetadataEditor};
use sources::{LyricsStorage, SourceEntityKind, SourceMetadataError as Error};
use std::sync::Arc;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct LyricsEdit {
    pub text: String,
    pub storage: LyricsStorage,
    #[serde(default)]
    pub bilingual: Option<BilingualDraft>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct BilingualDraft {
    translation: String,
    language: String,
    base: Option<::lyrics::LyricsBundle>,
    expected: Option<String>,
    #[serde(default)]
    expected_embedded: Option<String>,
    #[serde(default)]
    embedded_allowed: bool,
}

/// Desktop-only local editor state; no change to the legacy web/mobile record.
#[derive(Clone)]
pub struct MetadataBilingualLyrics {
    pub original: String,
    pub translation: String,
    pub language: String,
    pub has_local_translation: bool,
    pub embedded_available: bool,
    pub embedded_present: bool,
    base: Option<::lyrics::LyricsBundle>,
    expected: Option<String>,
    expected_embedded: Option<String>,
}

fn invalid_bilingual() -> Error {
    Error::InvalidInput(localization::tr("Both lyric fields must contain supported plain or line-timed lyrics. Existing rich lyrics cannot be overwritten here."))
}

fn editable_document(document: &::lyrics::LyricsDocument) -> bool {
    document.offset_millis == 0 && document.label.is_none()
        && document.subtitle_file.is_none() && document.agents.is_empty()
        && document.lines.iter().all(|line| line.end_millis.is_none() && line.cue_lines.is_empty())
}

impl BilingualDraft {
    fn bundle(&self, original_text: &str) -> Result<::lyrics::LyricsBundle, Error> {
        use ::lyrics::{LyricsBundle, LyricsOrigin, LyricsRole, lyrics_to_lrc_text};
        let language = ::lyrics::local_translation_language(&self.language).ok_or_else(invalid_bilingual)?;
        let documents = self.base.as_ref().map_or(&[][..], |bundle| bundle.documents());
        let old_original = documents.iter().find(|doc| doc.role == LyricsRole::Original);
        if documents.iter().filter(|doc| doc.role == LyricsRole::Original).count() > 1 {
            return Err(invalid_bilingual());
        }
        let original = if let Some(doc) = old_original.filter(|doc| lyrics_to_lrc_text(doc, 0) == original_text) {
            doc.clone()
        } else {
            if old_original.is_some_and(|doc| !editable_document(doc)) {
                return Err(invalid_bilingual());
            }
            let parsed = ::lyrics::lyrics_from_edited_text(original_text).ok_or_else(invalid_bilingual)?;
            let [doc] = parsed.documents() else { return Err(invalid_bilingual()); };
            if doc.role != LyricsRole::Original {
                return Err(invalid_bilingual());
            }
            let mut doc = doc.clone();
            if let Some(previous) = old_original {
                doc.language = previous.language.clone();
            }
            doc
        };
        let old_translation = documents.iter().find(|doc| doc.role == LyricsRole::Translation
            && doc.language.as_deref() == Some(language.as_str()));
        let translated = if let Some(doc) = old_translation.filter(|doc| lyrics_to_lrc_text(doc, 0) == self.translation) {
            doc.clone()
        } else {
            if old_translation.is_some_and(|doc| !editable_document(doc)) {
                return Err(invalid_bilingual());
            }
            // Do not flatten an imported multi-document file into a single translation.
            let parsed = ::lyrics::lyrics_from_edited_text(&self.translation).ok_or_else(invalid_bilingual)?;
            if !matches!(parsed.documents(), [doc] if doc.role == LyricsRole::Original) {
                return Err(invalid_bilingual());
            }
            ::lyrics::local_translation_document(&original, &self.translation, &language)
                .ok_or_else(invalid_bilingual)?
        };
        let mut result = vec![original];
        let mut replaced = false;
        for doc in documents.iter().filter(|doc| doc.role != LyricsRole::Original) {
            if doc.role == LyricsRole::Translation && doc.language.as_deref() == Some(language.as_str()) {
                if replaced { return Err(invalid_bilingual()); }
                result.push(translated.clone());
                replaced = true;
            } else {
                result.push(doc.clone());
            }
        }
        if !replaced {
            result.push(translated);
        }
        let bundle = LyricsBundle::from_documents(LyricsOrigin::Local, result);
        ::lyrics::local_bilingual_ttml(&bundle).ok_or_else(invalid_bilingual)?;
        Ok(bundle)
    }
}

impl LyricsEdit {
    fn validate_bilingual_storage(&self, draft: &BilingualDraft) -> Result<(), Error> {
        if self.storage == LyricsStorage::Sidecar
            || (self.storage == LyricsStorage::Embedded && draft.embedded_allowed && draft.expected.is_none())
        {
            Ok(())
        } else {
            Err(Error::Unavailable)
        }
    }

    pub(super) fn validate_bilingual(&self) -> Result<(), Error> {
        if let Some(draft) = &self.bilingual {
            self.validate_bilingual_storage(draft)?;
            draft.bundle(&self.text)?;
        }
        Ok(())
    }
}

#[cfg_attr(feature = "bindings", derive(uniffi::Record))]
pub struct MetadataLyricsSettings {
    pub storages: Vec<LyricsStorage>,
    pub storage: LyricsStorage,
    pub can_search: bool,
    pub artist: String,
    pub title: String,
    pub text: Option<String>,
}

impl MetadataEditor {
    pub async fn bilingual_lyrics_settings(&self) -> Result<Option<MetadataBilingualLyrics>, Error> {
        use ::lyrics::{LyricsRole, lyrics_to_lrc_text};
        let runtime = self.source.shared.runtime.clone();
        super::on_runtime(runtime, async {
            let session = self.lyrics_session().await?;
            let EditDestination::Files(files) = &session.destination else { return Ok(None); };
            if !files.supports_bilingual_sidecar() {
                return Ok(None);
            }
            if let Some(edit) = self.state().lyrics.clone() {
                if let Some(draft) = edit.bilingual {
                    return Ok(Some(MetadataBilingualLyrics {
                        original: edit.text,
                        translation: draft.translation,
                        language: draft.language,
                        has_local_translation: draft.expected.is_some() || draft.base.as_ref().is_some_and(|bundle| {
                            bundle.documents().iter().any(|doc| doc.role == LyricsRole::Translation)
                        }),
                        embedded_available: draft.embedded_allowed,
                        embedded_present: draft.expected_embedded.is_some(),
                        base: draft.base,
                        expected: draft.expected,
                        expected_embedded: draft.expected_embedded,
                    }));
                }
            }
            let stored = self.source.shared.settings.load();
            let preferred = &stored.ui.lyrics.preferences.preferred_translation_language;
            let mut language = ::lyrics::local_translation_language(preferred).unwrap_or_else(|| "pt".into());
            let (expected, mut base) = files.bilingual_editor_documents(language.clone()).await?;
            // An established paired sidecar remains authoritative. Never remove or hide it
            // merely because the user changes another metadata field.
            let embedded_snapshot = if expected.is_none() {
                files.bilingual_embedded_snapshot().await.ok()
            } else {
                None
            };
            let embedded_available = embedded_snapshot.is_some();
            let expected_embedded = embedded_snapshot.flatten();
            let embedded_present = expected_embedded.is_some();
            if let Some(text) = &expected_embedded {
                let exact = ::lyrics::parse_local_bilingual_ttml(::lyrics::LyricsOrigin::Local, text)
                    .ok_or(Error::Conflict)?;
                // Tie displayed documents to the same exact snapshot used for saving.
                // If there was no race, keep additional companion translations we read.
                if !base.as_ref().is_some_and(|bundle| bundle.documents().starts_with(exact.documents())) {
                    base = Some(exact);
                }
            }
            let docs = base.as_ref().map_or(&[][..], |bundle| bundle.documents());
            let original = docs.iter().find(|doc| doc.role == LyricsRole::Original)
                .map(|doc| lyrics_to_lrc_text(doc, 0)).unwrap_or_default();
            let translated = docs.iter().find(|doc| doc.role == LyricsRole::Translation
                && doc.language.as_deref() == Some(language.as_str()))
                .or_else(|| docs.iter().find(|doc| doc.role == LyricsRole::Translation));
            if let Some(code) = translated.and_then(|doc| doc.language.as_ref()) {
                language = code.clone();
            }
            let translation = translated.map(|doc| lyrics_to_lrc_text(doc, 0)).unwrap_or_default();
            let has_local_translation = expected.is_some() || translated.is_some();
            Ok(Some(MetadataBilingualLyrics {
                original, translation, language, has_local_translation,
                embedded_available, embedded_present, base, expected, expected_embedded,
            }))
        }).await
    }

    /// Stage even invalid drafts: Save must never fall back to a stale valid draft.
    pub fn set_bilingual_lyrics(&self, original: String, translation: String, language: String, storage: LyricsStorage, settings: &MetadataBilingualLyrics) -> Result<(), Error> {
        let edit = LyricsEdit {
            text: original,
            storage,
            bilingual: Some(BilingualDraft {
                translation, language, base: settings.base.clone(), expected: settings.expected.clone(),
                expected_embedded: settings.expected_embedded.clone(),
                embedded_allowed: settings.embedded_available,
            }),
        };
        // Avoid parsing and serializing the entire pair on every GTK keystroke.
        // The full loss check runs in prepare_save and again before writing.
        let draft = edit.bilingual.as_ref().expect("bilingual draft");
        let valid = !edit.text.trim().is_empty() && !draft.translation.trim().is_empty()
            && edit.text.len().saturating_add(draft.translation.len()) <= ::lyrics::LOCAL_BILINGUAL_MAX_BYTES
            && ::lyrics::local_translation_language(&draft.language).is_some()
            && (storage == LyricsStorage::Sidecar
                || (storage == LyricsStorage::Embedded && draft.embedded_allowed && draft.expected.is_none()));
        self.state().lyrics = Some(edit);
        if valid { Ok(()) } else { Err(invalid_bilingual()) }
    }

    pub async fn resolve_original_lyrics(&self, result: ::lyrics::LyricsSearchResult) -> Result<Option<String>, Error> {
        self.resolve_lyrics_impl(result, true).await
    }

    /// Only explicitly selected, bounded UTF-8 local text files are imported.
    pub async fn import_local_lyrics_text(&self, path: std::path::PathBuf) -> Result<String, Error> {
        use std::io::Read;
        self.source.shared.runtime.spawn_blocking(move || {
            let limit = ::lyrics::LOCAL_BILINGUAL_MAX_BYTES;
            if !path.extension().and_then(|value| value.to_str()).is_some_and(|value| {
                value.eq_ignore_ascii_case("txt") || value.eq_ignore_ascii_case("lrc")
            }) {
                return Err(invalid_bilingual());
            }
            // Check the selected path before opening too: pipes/devices must not
            // block the import worker, and oversized files need not be opened.
            let metadata = std::fs::symlink_metadata(&path).map_err(|error| Error::Write(error.to_string()))?;
            if !metadata.file_type().is_file() || metadata.len() > limit as u64 {
                return Err(Error::Unavailable);
            }
            let file = std::fs::File::open(path).map_err(|error| Error::Write(error.to_string()))?;
            if !file.metadata().map_err(|error| Error::Write(error.to_string()))?.is_file() {
                return Err(Error::Unavailable);
            }
            let mut bytes = Vec::new();
            file.take(limit as u64 + 1).read_to_end(&mut bytes).map_err(|error| Error::Write(error.to_string()))?;
            if bytes.len() > limit {
                return Err(invalid_bilingual());
            }
            let text = String::from_utf8(bytes).map_err(|_| invalid_bilingual())?;
            let text = text.trim_start_matches('\u{feff}');
            // This editor accepts a single plain/LRC document per field, not a new paired file.
            let parsed = ::lyrics::lyrics_from_edited_text(text).ok_or_else(invalid_bilingual)?;
            if !matches!(parsed.documents(), [doc] if doc.role == ::lyrics::LyricsRole::Original && editable_document(doc)) {
                return Err(invalid_bilingual());
            }
            Ok(text.to_string())
        }).await.map_err(|error| Error::Write(error.to_string()))?
    }

    async fn resolve_lyrics_impl(
        &self,
        result: ::lyrics::LyricsSearchResult,
        original_only: bool,
    ) -> Result<Option<String>, Error> {
        let runtime = self.source.shared.runtime.clone();
        super::on_runtime(runtime, async {
            let stored = self.source.shared.settings.load();
            let settings = &stored.ui;
            if !settings
                .lyrics
                .preferences
                .external_lyrics_network_allowed(settings.no_third_parties())
                || !settings
                    .lyrics
                    .preferences
                    .external_lyrics_providers
                    .contains(&result.provider)
            {
                return Ok(None);
            }
            let providers = self
                .source
                .shared
                .plugins
                .lyrics_providers(std::slice::from_ref(&result.provider));
            let bundle = self
                .source
                .shared
                .runtime
                .spawn(
                    async move { ::lyrics::lyrics_from_search_result(&providers, &result).await },
                )
                .await
                .map_err(|error| Error::Write(error.to_string()))?
                .map_err(Error::Write)?;
            Ok(bundle.and_then(|bundle| {
                let document = if original_only {
                    bundle.documents().iter().find(|doc| doc.role == ::lyrics::LyricsRole::Original)
                } else {
                    bundle.selected_document(&settings.lyrics.preferences)
                };
                document.map(|document| ::lyrics::lyrics_to_lrc_text(document, 0))
            }))
        })
        .await
    }

    async fn lyrics_session(&self) -> Result<Arc<EditSession>, Error> {
        if self.draft.kind != SourceEntityKind::Track {
            return Err(Error::Unavailable);
        }
        if let Some(session) = &self.session {
            return Ok(session.clone());
        }
        let scope = self.batch.as_ref().ok_or(Error::Unavailable)?;
        if scope.indices.len() != 1 {
            return Err(Error::Unavailable);
        }
        scope
            .batch
            .session(scope.indices[0])
            .await
            .map(|(session, _)| session)
    }
}

#[cfg_attr(feature = "bindings", uniffi::export)]
impl MetadataEditor {
    pub async fn lyrics_settings(&self) -> Result<MetadataLyricsSettings, Error> {
        let runtime = self.source.shared.runtime.clone();
        super::on_runtime(runtime, async {
            let session = self.lyrics_session().await?;
            let catalog = self.source.shared.catalog.clone();
            let storages = self
                .source
                .shared
                .runtime
                .spawn(async move {
                    sources::lyrics_storage(session.source.as_ref(), &catalog, &session.media_uri)
                        .await
                })
                .await
                .map_err(|error| Error::Write(error.to_string()))?;
            let stored = self.source.shared.settings.load();
            let settings = &stored.ui;
            let state = self.state();
            let storage = state
                .lyrics
                .as_ref()
                .map(|lyrics| lyrics.storage)
                .filter(|storage| storages.contains(storage))
                .or_else(|| {
                    LyricsStorage::preferred(
                        &storages,
                        settings.lyrics.preferences.save_lyrics_as_sidecar,
                    )
                })
                .unwrap_or(LyricsStorage::Server);
            Ok(MetadataLyricsSettings {
                can_search: settings
                    .lyrics
                    .preferences
                    .external_lyrics_network_allowed(settings.no_third_parties()),
                storages,
                storage,
                artist: state.values.get("artist").cloned().unwrap_or_default(),
                title: state.values.get("title").cloned().unwrap_or_default(),
                text: state.lyrics.as_ref().map(|lyrics| lyrics.text.clone()),
            })
        })
        .await
    }

    pub async fn search_lyrics(
        &self,
        artist: String,
        title: String,
    ) -> Result<Vec<::lyrics::LyricsSearchResult>, Error> {
        let runtime = self.source.shared.runtime.clone();
        super::on_runtime(runtime, async {
            let stored = self.source.shared.settings.load();
            let settings = &stored.ui;
            if !settings
                .lyrics
                .preferences
                .external_lyrics_network_allowed(settings.no_third_parties())
            {
                return Ok(Vec::new());
            }
            if artist.trim().is_empty() && title.trim().is_empty() {
                return Ok(Vec::new());
            }
            let providers = self
                .source
                .shared
                .plugins
                .lyrics_providers(&settings.lyrics.preferences.external_lyrics_providers);
            self.source
                .shared
                .runtime
                .spawn(async move {
                    ::lyrics::search_lyrics(&providers, artist.trim(), title.trim()).await
                })
                .await
                .map_err(|error| Error::Write(error.to_string()))?
                .map_err(Error::Write)
        })
        .await
    }

    pub async fn resolve_lyrics(&self, result: ::lyrics::LyricsSearchResult) -> Result<Option<String>, Error> {
        self.resolve_lyrics_impl(result, false).await
    }

    pub fn set_lyrics(&self, text: String, storage: LyricsStorage) {
        self.state().lyrics = Some(LyricsEdit { text, storage, bilingual: None });
    }
}

impl EditSession {
    pub(super) async fn save_lyrics(
        &self,
        owner: &crate::source::SourceOwner,
        edit: &LyricsEdit,
    ) -> Result<Option<String>, Error> {
        if let Some(draft) = &edit.bilingual {
            edit.validate_bilingual_storage(draft)?;
            let bundle = draft.bundle(&edit.text)?;
            let EditDestination::Files(files) = &self.destination else { return Err(Error::Unavailable); };
            let (text, revision) = match edit.storage {
                LyricsStorage::Sidecar => files.save_bilingual_sidecar(&bundle, draft.expected.clone()).await?,
                LyricsStorage::Embedded => files.save_bilingual_embedded(
                    &owner.shared.catalog, &bundle, draft.expected_embedded.clone(),
                ).await?,
                _ => return Err(Error::Unavailable),
            };
            if let Some(source) = &self.source {
                source.refresh_written_lyrics(&owner.shared.catalog);
            }
            owner.lyrics_edited(crate::source::EditedLyrics {
                uri: self.media_uri.clone(),
                text,
                subtitle_file: None,
            });
            return Ok(revision);
        }
        let text = ::lyrics::lyrics_from_edited_text(&edit.text)
            .and_then(|bundle| {
                // The legacy editor must not flatten a multi-document input to one LRC.
                let [document] = bundle.documents() else { return None; };
                Some(::lyrics::lyrics_to_lrc_text(document, 0))
            })
            .ok_or_else(|| {
                Error::InvalidInput(localization::tr(localization::msgid("No lyrics")))
            })?;
        let (revision, subtitle_file) = match &self.destination {
            EditDestination::Files(files) => (
                files
                    .save_lyrics(
                        &owner.shared.catalog,
                        &text,
                        edit.storage == LyricsStorage::Sidecar,
                    )
                    .await?,
                None,
            ),
            EditDestination::Server { .. } => {
                let source = self.source.as_ref().ok_or(Error::Unavailable)?;
                let written = source
                    .write_lyrics(
                        &owner.shared.catalog,
                        &self.media_uri,
                        &text,
                        edit.storage == LyricsStorage::Sidecar,
                        None,
                    )
                    .await?;
                source.refresh_written_lyrics(&owner.shared.catalog);
                (None, written)
            }
        };
        owner.lyrics_edited(crate::source::EditedLyrics {
            uri: self.media_uri.clone(),
            text,
            subtitle_file,
        });
        Ok(revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freequency_local_lyrics_editor_preserves_independent_documents() {
        let original = "[00:01.000]First\n[00:04.000]Second";
        let first = BilingualDraft {
            translation: "[00:01.500]Um\n[00:04.500]Dois".into(),
            language: "pt-BR".into(),
            base: None,
            expected: None,
            expected_embedded: None,
            embedded_allowed: false,
        }.bundle(original).unwrap();
        let expanded = BilingualDraft {
            translation: "Uno\nDos".into(),
            language: "es".into(),
            base: Some(first.clone()),
            expected: None,
            expected_embedded: None,
            embedded_allowed: false,
        }.bundle(original).unwrap();
        assert_eq!(&expanded.documents()[..2], first.documents());
        assert_eq!(expanded.documents()[2].lines[0].start_millis, Some(1000));
        let replacement = BilingualDraft {
            translation: "[00:02.000]Novo\n[00:05.000]Outro".into(),
            language: "pt".into(),
            base: Some(expanded.clone()),
            expected: None,
            expected_embedded: None,
            embedded_allowed: false,
        }.bundle(original).unwrap();
        assert_eq!(replacement.documents()[0], expanded.documents()[0]);
        assert_eq!(replacement.documents()[2], expanded.documents()[2]);
        assert_eq!(replacement.documents()[1].lines[0].start_millis, Some(2000));
    }

    #[test]
    fn freequency_local_lyrics_editor_refuses_blank_invalid_and_lossy_drafts() {
        let original = "[00:01.000]One";
        let mut draft = BilingualDraft {
            translation: "Um".into(),
            language: "pt".into(),
            base: None,
            expected: None,
            expected_embedded: None,
            embedded_allowed: false,
        };
        let mut base = draft.bundle(original).unwrap();
        base.documents_mut()[0].lines[0].end_millis = Some(1500);
        draft.base = Some(base.clone());
        assert_eq!(draft.bundle(original).unwrap().documents()[0], base.documents()[0]);
        assert!(draft.bundle("[00:02.000]Different").is_err());
        draft.translation.clear();
        assert!(draft.bundle(original).is_err());
        draft.translation = "Um".into();
        draft.language = "../pt".into();
        assert!(draft.bundle(original).is_err());
    }
}

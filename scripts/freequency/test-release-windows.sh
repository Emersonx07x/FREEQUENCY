#!/usr/bin/env bash
# Focused deterministic regressions; no real account, device, music folder or network test.
# Run optionally on the same MSYS2 environment as the Windows package.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
export LUAU_CXXFLAGS="-DLUA_USE_LONGJMP=1"
export RUFIN_VERSION=0.3.1
export CMAKE_GENERATOR=Ninja
# A test filter that unexpectedly matches zero tests must fail the gate.
run_filter() {
  local package="$1" filter="$2" listing
  listing="$(cargo test --locked --release -p "$package" --lib "$filter" -- --list)"
  printf '%s\n' "$listing"
  if ! grep -E -q ':[[:space:]]+test$' <<< "$listing"; then
    echo "No test found: $package / $filter" >&2
    exit 4
  fi
  cargo test --locked --release -p "$package" --lib "$filter"
}
run_filter rufin-core every_setting_is_a_choice_or_state
run_filter rufin-core freequency_connect_shortcuts_
run_filter ui freequency_panel_edge_
run_filter ui freequency_album_
run_filter ui bottom_player_actions_
run_filter rufin-core freequency_appearance_state_preserves_existing_choices_and_artwork_paths
run_filter rufin-core category_preferences_round_trip_and_reset_without_album_tags
run_filter library presentation_group_indices_are_unique_and_storage_codes_unchanged
run_filter ui keeps_existing_artist_photo_preference_keys
run_filter ui recognizes_real_animated_gif_and_webp_and_rejects_invalid_input
run_filter audio-processing artist_motion_mux_
run_filter ui artist_motion_video_import_
run_filter ui motion_cap_preserves_source_timeline
run_filter ui motion_clock_restarts_after_a_long_stall
run_filter ui freequency_vinyl_elapsed_
run_filter ui quick_editor_does_not_convert_other_profiles
run_filter rufin-core start_maximized_defaults_on_windows_and_keeps_explicit_choices
run_filter rufin-core freequency_minimize_to_tray_
run_filter ui freequency_minimize_to_tray_
run_filter desktop-integration native_tray_menu_maps_every_command
run_filter desktop-integration freequency_tray_playback_
run_filter desktop-integration freequency_tray_panel_
run_filter desktop-integration freequency_recognition_
run_filter ui freequency_tray_panel_cache_
run_filter ui freequency_tray_output_guard_
run_filter rufin-core performance_profile_limits_and_migrates_without_rewriting_preferences
run_filter rufin-core radio_favorites_migrate_and_survive_settings_reload
run_filter rufin-core discord_status_migration_is_persisted_and_can_be_changed_back
run_filter rufin-core migrates_empty_and_upstream_ids_but_keeps_custom_ids
run_filter rufin-core lastfm_requires_a_result_for_every_submitted_listen
run_filter ui normalizes_names_without_guessing_codecs_or_quality
run_filter ui artist_ambience_is_bounded_and_handles_missing_artwork
run_filter ui lyric_deadline_
run_filter ui lyrics_finish_line
run_filter ui rapid_lyrics_do_not_fall_back_to_long_scrolls
run_filter metadata-lookup freequency_commons_search_filters_and_orders_images
run_filter cli freequency_empty_open_payload_is_window_only
run_filter cli freequency_windows_gui_mutex_
echo 'Focused Rust regression tests passed.'

#!/usr/bin/env bash
# Focused deterministic regressions; no real account, device, music folder or network test.
# Run optionally on the same MSYS2 environment as the Windows package.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
export LUAU_CXXFLAGS="-DLUA_USE_LONGJMP=1"
export RUFIN_VERSION=0.6.1
export CMAKE_GENERATOR=Ninja
# Match the installer build-info inputs for this exact commit. Otherwise
# build-info and dependent crates are invalidated when the installer starts.
export RUFIN_PACKAGE="Windows installer"
commit="$(git rev-parse --short HEAD 2>/dev/null || printf source-archive)"
export RUFIN_COMMIT="${commit}-freequency-v0.6.1"
# Fail early on production-only diagnostics (including dead code hidden by
# cfg(test)). Match the stable release-package Cargo invocations for the app
# and Windows CLI; no test targets or extra features, and no codegen/linking.
# Keep the invocations separate as in CMake to preserve feature resolution.
cargo check --locked --release --package rufin
cargo check --locked --release --package cli
# List tests once per package/target/feature mode, then preserve each isolated Cargo test
# invocation (including Cargo runtime environment and pass/fail semantics).
declare -a groups=()
declare -A filters=()
run_filter() {
  local package="$1" filter="$2" target="${3:-lib}"
  local group="$package/$target"
  if [[ ! -v 'filters[$group]' ]]; then
    groups+=("$group")
    filters[$group]=""
  fi
  filters[$group]+="$filter"$'\n'
}
# The rating regression is in the explicit integration harness, not --lib.
# Check this newly corrected target first without changing any test selection.
run_filter library freequency_smart_rating_membership_ integration
run_filter rufin-core every_setting_is_a_choice_or_state
run_filter rufin-core freequency_album_artwork_refresh_
run_filter rufin-core freequency_connect_shortcuts_
run_filter rufin-core freequency_shortcut_titles_
run_filter rufin-core freequency_shortcut_dock_
run_filter rufin-core every_default_parses_and_no_two_actions_share_a_default
run_filter rufin-core freequency_sidebar_
run_filter rufin-core freequency_panel_memory_
run_filter ui freequency_panel_memory_
run_filter ui freequency_sidebar_
run_filter library freequency_sidebar_
run_filter ui freequency_panel_edge_
run_filter ui freequency_queue_clear_
run_filter rufin-core clearing_queue_
run_filter ui freequency_brand_hover_
run_filter ui freequency_album_
run_filter ui freequency_library_grid_
run_filter ui freequency_library_window_
run_filter ui freequency_folder_grid_
run_filter rufin-core freequency_folder_grid_
run_filter rufin-core freequency_folder_status_
run_filter rufin-core freequency_folder_navigation_
run_filter rufin-core freequency_folder_shortcut_
run_filter web freequency_folder_web_navigation_
run_filter rufin-core freequency_folder_playback_
run_filter rufin-core freequency_folder_import_
run_filter ui freequency_folder_navigation_
run_filter ui freequency_folder_tree_
run_filter ui collection_grid_columns_follow_the_shared_card_width_band
run_filter ui bottom_player_actions_
run_filter ui freequency_dock_
run_filter rufin-core freequency_dock_restart_
run_filter ui freequency_playback_palette_
run_filter ui freequency_reorder_cursor_
run_filter ui adaptive_accent_tests
run_filter ui route_stack_tests
run_filter rufin-core freequency_equalizer_history_
run_filter rufin-core freequency_equalizer_peak_window_
run_filter lyrics freequency_local_lyrics_
run_filter sources freequency_local_lyrics_
# Real temporary WAV album and PNG cover, no user library.
run_filter sources freequency_album_artwork_save_publishes_without_a_rescan
run_filter sources freequency_metadata_track_artist_edit_preserves_album_and_other_track
run_filter rufin-core freequency_local_lyrics_
run_filter rufin-core freequency_appearance_state_preserves_existing_choices_and_artwork_paths
run_filter rufin-core category_preferences_round_trip_and_reset_without_album_tags
run_filter library presentation_group_indices_are_unique_and_storage_codes_unchanged
run_filter ui keeps_existing_artist_photo_preference_keys
run_filter ui recognizes_real_animated_gif_and_webp_and_rejects_invalid_input
run_filter audio-processing artist_motion_mux_
run_filter ui artist_motion_video_import_
run_filter ui motion_cap_preserves_source_timeline
run_filter ui motion_clock_restarts_after_a_long_stall
run_filter ui motion_clock_recovers_from_continuously_expired_frames
run_filter ui freequency_vinyl_elapsed_
run_filter ui quick_editor_does_not_convert_other_profiles
run_filter rufin-core start_maximized_defaults_on_windows_and_keeps_explicit_choices
run_filter rufin-core freequency_minimize_to_tray_
run_filter ui freequency_minimize_to_tray_
run_filter rufin-core freequency_window_behavior_
run_filter ui freequency_tray_window_click_
run_filter ui freequency_window_restore_
run_filter ui freequency_window_fullscreen_
run_filter ui freequency_control_context_menu_
run_filter desktop-integration native_tray_menu_maps_every_command
run_filter desktop-integration freequency_tray_playback_
run_filter desktop-integration freequency_tray_panel_
run_filter desktop-integration freequency_recognition_
run_filter ui freequency_recognition_dock_
run_filter ui freequency_radio_mode_
run_filter ui freequency_radio_page_
run_filter ui freequency_metadata_pages_
run_filter ui freequency_metadata_close_
run_filter ui freequency_metadata_identity_
run_filter rufin-core freequency_smart_playlist_search_
run_filter ui freequency_smart_playlist_limit_
run_filter ui freequency_artwork_drop_
run_filter ui freequency_lyrics_timing_
run_filter rufin-core freequency_recognition_history_
run_filter library freequency_recognition_local_
run_filter ui freequency_tray_panel_cache_
run_filter ui freequency_tray_output_guard_
run_filter ui freequency_local_output_
run_filter rufin-core performance_profile_limits_and_migrates_without_rewriting_preferences
run_filter rufin-core radio_favorites_migrate_and_survive_settings_reload
run_filter rufin-core freequency_radio_favorite_navigation_
run_filter rufin-core freequency_radio_queue_
run_filter rufin-core discord_status_migration_is_persisted_and_can_be_changed_back
run_filter rufin-core migrates_empty_and_upstream_ids_but_keeps_custom_ids
run_filter rufin-core lastfm_requires_a_result_for_every_submitted_listen
run_filter ui normalizes_names_without_guessing_codecs_or_quality
run_filter ui artist_ambience_is_bounded_and_handles_missing_artwork
run_filter ui freequency_artist_media_
run_filter rufin-core freequency_artist_media_
run_filter ui freequency_artist_header_
run_filter ui freequency_artist_navigation_
run_filter rufin-core freequency_artist_header_
run_filter ui lyric_deadline_
run_filter ui lyrics_finish_line
run_filter ui rapid_lyrics_do_not_fall_back_to_long_scrolls
run_filter metadata-lookup freequency_commons_search_filters_and_orders_images
run_filter cli freequency_empty_open_payload_is_window_only
run_filter cli freequency_windows_gui_mutex_
run_filter ui freequency_clean_shutdown_
run_filter rufin-core freequency_clean_shutdown_
run_filter desktop-integration freequency_clean_shutdown_
run_filter ui native_drag_cover_is_bounded_for_all_aspect_ratios
run_filter ui freequency_media_drag_
run_filter ui freequency_suggestion_keyboard_
run_filter rufin-core freequency_visual_resource_policy_preserves_profile_budgets
run_filter ui economical_budget_evicts_retained_textures_but_keeps_visible_ones
run_filter rufin-core freequency_modules_
run_filter rufin-core freequency_scrobbling_status_
run_filter ui freequency_cache_
run_filter artwork freequency_cover_priority_
run_filter ui freequency_cover_priority_
run_filter artwork freequency_cache_
run_filter artwork cached_native_artwork_reuses_pixels_without_resolving_a_provider
run_filter ui freequency_peak_meter_
run_filter ui freequency_sleep_timer_
run_filter rufin-core freequency_sleep_timer_
run_filter ui freequency_quick_settings_
run_filter windows-updater freequency_update_release_
run_filter windows-updater freequency_update_cache_
run_filter windows-updater installed_layout_requires_the_canonical_root_and_uninstaller
run_filter rufin-core freequency_release_history_
run_filter rufin-core freequency_export_
run_filter rufin-core freequency_update_backend_
run_filter rufin-core freequency_release_scheduler_
# 0.6.1 integration gate: additions not covered by the inherited filters.
run_filter lyrics freequency_bilingual_color_modes_preserve_legacy_and_saved_custom_colors
run_filter rufin-core freequency_bilingual_colors_round_trip_as_choices
run_filter ui freequency_bilingual_color_css_respects_mode_and_custom_fallback
run_filter rufin-core freequency_untimed_radio_projection_keeps_companions_without_a_clock
run_filter web restricted_controller_preserves_saved_lan_and_disabled_default
run_filter rufin-core freequency_room_exit_

# Independently verify the default, std-only handshake configuration. Keep
# it separate from the candidate feature even though it is the same crate.
run_filter windows-updater relaunch_protocol_accepts_only_owned_status_messages lib-default

for group in "${groups[@]}"; do
  started="$SECONDS"
  package="${group%%/*}"
  target="${group#*/}"
  features=()
  target_args=(--lib)
  case "$target" in
    lib)
      if [[ "$package" == windows-updater ]]; then
        features=(--no-default-features --features windows-update-candidate)
      fi
      ;;
    lib-default)
      [[ "$package" == windows-updater ]] || exit 4
      features=(--no-default-features)
      ;;
    *)
      target_args=(--test "$target")
      ;;
  esac
  listing="$(cargo test --locked --release -p "$package" "${target_args[@]}" "${features[@]}" -- --list)"
  printf '%s\n' "$listing"
  if [[ "$target" == lib-default ]] && grep -E 'candidate::tests::|freequency_update_release_' <<< "$listing"; then
    echo 'Unexpected candidate tests in the default handshake build.' >&2
    exit 5
  fi
  # Reject every stale selector against the actual compiled native target.
  while IFS= read -r filter; do
    [[ -n "$filter" ]] || continue
    if ! grep -E ':[[:space:]]+test$' <<< "$listing" | grep -F -- "$filter" > /dev/null; then
      echo "No test found: $group / $filter" >&2
      exit 4
    fi
  done <<< "${filters[$group]}"
  while IFS= read -r filter; do
    [[ -n "$filter" ]] || continue
    cargo test --locked --release -p "$package" "${target_args[@]}" "${features[@]}" "$filter"
  done <<< "${filters[$group]}"
  printf 'Regression target %s: %ss\n' "$group" "$((SECONDS - started))"
done
echo 'Focused Rust regression tests passed.'

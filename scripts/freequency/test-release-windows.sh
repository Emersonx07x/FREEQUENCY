#!/usr/bin/env bash
# Focused deterministic regressions; no real account, device, music folder or network test.
# Run optionally on the same MSYS2 environment as the Windows package.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
export LUAU_CXXFLAGS="-DLUA_USE_LONGJMP=1"
export RUFIN_VERSION=0.5.0
export CMAKE_GENERATOR=Ninja
# Match the installer build-info inputs for this exact commit. Otherwise
# build-info and dependent crates are invalidated when the installer starts.
export RUFIN_PACKAGE="Windows installer"
commit="$(git rev-parse --short HEAD 2>/dev/null || printf source-archive)"
export RUFIN_COMMIT="${commit}-freequency-v0.5.0"
# List tests once per package, then preserve each existing isolated Cargo test
# invocation (including Cargo runtime environment and pass/fail semantics).
declare -a packages=()
declare -A filters=()
run_filter() {
  local package="$1" filter="$2"
  if [[ ! -v 'filters[$package]' ]]; then
    packages+=("$package")
    filters[$package]=""
  fi
  filters[$package]+="$filter"$'\n'
}
run_filter rufin-core every_setting_is_a_choice_or_state
run_filter rufin-core freequency_connect_shortcuts_
run_filter ui freequency_panel_edge_
run_filter ui layout_compacts_left_before_hiding_requested_right_sidebar
run_filter ui right_sidebar_drag_preserves_both_usable_panes
run_filter ui left_drag_uses_the_window_capacity_owner_during_the_drag
run_filter ui right_drag_range_is_the_total_supported_sidebar_width_range
run_filter ui layout_hides_configured_left_sidebar
run_filter ui layout_keeps_main_floor_at_window_minimum
run_filter ui freequency_album_
run_filter ui bottom_player_actions_
run_filter ui freequency_dock_
run_filter ui discovery_replaces_stale_devices_but_keeps_the_selected_output
run_filter ui floating_player_leaves_enough_width_and_preserves_special_layouts
run_filter ui desktop_player_preserves_now_playing_identity_width
run_filter ui bottom_player_progress_width_scales_with_the_center_column
run_filter ui centered_progress_budget_preserves_both_side_allocations
run_filter ui player_volume_uses_the_matching_symbolic_icon
run_filter ui seek_preview_waits_for_backend_acknowledgement
run_filter ui seek_preview_stays_under_the_pointer_until_release
run_filter lyrics freequency_local_lyrics_
run_filter sources freequency_local_lyrics_
run_filter rufin-core freequency_local_lyrics_
run_filter rufin-core freequency_appearance_state_preserves_existing_choices_and_artwork_paths
run_filter rufin-core category_preferences_round_trip_and_reset_without_album_tags
run_filter library presentation_group_indices_are_unique_and_storage_codes_unchanged
run_filter library installation_refuses_newer_schema_without_rebuilding
run_filter library recovery_backup_preserves_unknown_data_without_overwriting
run_filter library export_runs_alongside_browsing_and_playback_and_releases_its_reader
run_filter library selected_restore_is_atomic_and_preserves_downloads
run_filter library empty_catalog_roundtrip_preserves_native_rank_and_authored_duplicates
run_filter library selected_groups_preserve_catalog_and_absent_groups_but_replace_empty_groups
run_filter ui artwork_decoding_uses_physical_size
run_filter rufin-core secret_storage_mode_preserves_stored_names
run_filter ui keeps_existing_artist_photo_preference_keys
run_filter ui recognizes_real_animated_gif_and_webp_and_rejects_invalid_input
run_filter audio-processing artist_motion_mux_
run_filter ui artist_motion_video_import_
run_filter ui motion_cap_preserves_source_timeline
run_filter ui motion_clock_restarts_after_a_long_stall
run_filter ui glow_follows_shape_without_filling_logo
run_filter ui saturated_artwork_beats_a_black_background
run_filter ui transparent_pixels_do_not_tint_the_accent
run_filter ui freequency_vinyl_elapsed_
run_filter ui quick_editor_does_not_convert_other_profiles
run_filter rufin-core start_maximized_defaults_on_windows_and_keeps_explicit_choices
run_filter rufin-core freequency_minimize_to_tray_
run_filter ui freequency_minimize_to_tray_
run_filter rufin-core freequency_window_behavior_
run_filter ui freequency_tray_window_click_
run_filter desktop-integration native_tray_menu_maps_every_command
run_filter desktop-integration freequency_tray_playback_
run_filter desktop-integration freequency_tray_panel_
run_filter desktop-integration freequency_recognition_
run_filter ui freequency_tray_panel_cache_
run_filter ui freequency_tray_output_guard_
run_filter ui hardware_selector_excludes_browser_and_renderer_streams
run_filter ui old_output_projection_does_not_label_a_new_device
run_filter ui local_selector_preserves_missing_configured_devices
run_filter ui unavailable_selected_output_does_not_mark_system_default_active
run_filter ui audio_output_cycle_wraps_in_both_directions
run_filter rufin-core reads_equalizer_apo_filter_forms
run_filter rufin-core shelves_sound_as_equalizer_apo_plays_them
run_filter rufin-core reads_decimal_commas_and_grouped_thousands
run_filter rufin-core reads_files_as_other_tools_save_them
run_filter rufin-core refuses_what_it_cannot_play_as_written
run_filter rufin-core exports_what_it_imports
run_filter rufin-core failed_queue_replacement_keeps_the_existing_run_and_can_be_retried
run_filter rufin-core volume_commit_persists_the_requested_value_after_older_backend_feedback
run_filter rufin-core stream_access_and_visualizer_settings_leave_the_audible_run_untouched
run_filter rufin-core a_lost_output_pauses_the_track_until_the_output_returns
run_filter rufin-core seeks_before_the_backend_loads_a_run_become_its_start_position
run_filter rufin-core a_held_output_goes_back_after_a_pause_or_when_another_app_asks
run_filter ui device_icon_only_uses_recognizable_name_hints
run_filter rufin-core performance_profile_limits_and_migrates_without_rewriting_preferences
run_filter rufin-core radio_favorites_migrate_and_survive_settings_reload
run_filter rufin-core discord_status_migration_is_persisted_and_can_be_changed_back
run_filter rufin-core migrates_empty_and_upstream_ids_but_keeps_custom_ids
run_filter rufin-core lastfm_requires_a_result_for_every_submitted_listen
run_filter ui normalizes_names_without_guessing_codecs_or_quality
run_filter ui artist_ambience_is_bounded_and_handles_missing_artwork
run_filter ui lyric_deadline_
run_filter rufin-core paused_queue_writer_retains_only_latest_membership_and_one_wakeup
run_filter rufin-core queue_save_coalesces_membership_order_and_latest_scalar_state
run_filter library freequency_queue_order_requires_permutation
run_filter rufin-core freequency_stale_reorder_preserves_queue
run_filter rufin-core refill_preserves_live_progress_and_prepared_positions
run_filter rufin-core library_changes_preserve_run_progress_prepared_next_and_positions
run_filter rufin-core restored_media_stays_paused_until_first_play_starts_one_resolution
run_filter rufin-core playback_modes_publish_their_state_without_an_active_run
run_filter rufin-core shuffled_batches_keep_placement_and_global_shuffle
run_filter rufin-core clearing_queue_without_current_keeps_the_active_run
run_filter rufin-core clearing_queue_with_current_stops_the_run_and_empties_the_session
run_filter rufin-core newer_captured_play_supersedes_pending_completion_and_stop_is_preserved
run_filter rufin-core queued_media_survives_restart_serialization
run_filter rufin-core released_completed_and_partial_downloads_rebind_on_attach
run_filter ui lyrics_finish_line
run_filter ui rapid_lyrics_do_not_fall_back_to_long_scrolls
run_filter ui karaoke_frames_resync_only_after_nonsequential_transitions
run_filter ui lyrics_follow_scroll_pause_expires
run_filter ui scrollbar_drag_suppresses_line_follow_even_after_the_pause_deadline
run_filter ui lyrics_loop_scrolls_to_the_intro_without_highlighting_it_or_resetting_instrumental_gaps
run_filter ui lyrics_scroll_centers_the_surface_instead_of_its_annotations
run_filter ui peak_holds_then_falls_independent_of_frame_rate
run_filter metadata-lookup freequency_commons_search_filters_and_orders_images
run_filter cli freequency_empty_open_payload_is_window_only
run_filter cli freequency_windows_gui_mutex_
run_filter ui native_drag_cover_is_bounded_for_all_aspect_ratios
run_filter ui drag_preview_artwork_never_starts_external_network_work
run_filter ui playlist_drag_value_roundtrips_the_media_uris
run_filter rufin-core freequency_visual_resource_policy_preserves_profile_budgets
run_filter ui economical_budget_evicts_retained_textures_but_keeps_visible_ones
run_filter rufin-core freequency_modules_
run_filter artwork cached_original_is_returned_for_its_binding
run_filter artwork source_invalidation_removes_only_that_native_binding_family
run_filter rufin-core pausing_cancels_active_work_and_keeps_the_job_queued
run_filter rufin-core restore_suspension_drains_active_work_and_holds_following_commands
run_filter rufin-core cancelling_removes_the_job_and_reconciles_its_staging_file
run_filter rufin-core stale_completed_transfer_cannot_commit_after_its_job_was_removed
run_filter rufin-core authoritative_rule_change_is_retained_while_prior_rules_prepare
run_filter rufin-core freequency_scrobbling_status_
run_filter rufin-core cover_cache_is_bounded_and_scoped_to_the_album_and_policy
run_filter rufin-core stale_cover_cannot_replace_the_current_track
run_filter rufin-core title_status_and_cover_with_logo_use_the_existing_app_asset
run_filter rufin-core radio_without_announced_song_has_no_misleading_links_or_timer
run_filter rufin-core lastfm_album_url_uses_the_album_display_artist
run_filter rufin-core musicbrainz_links_use_the_queue_snapshot_ids
run_filter rufin-core external_scrobbles_retain_the_service_duration_law
run_filter rufin-core a_play_that_counts_is_heard_long_enough_to_scrobble
run_filter rufin-core now_playing_keeps_only_the_track_stable_for_one_second
run_filter rufin-core account_identity_is_service_scoped_and_does_not_store_the_secret
run_filter rufin-core one_completed_play_owns_activity_and_each_delivery_target_once
run_filter rufin-core signature_excludes_transport_parameters
run_filter rufin-core session_mapping_requires_a_key
run_filter rufin-core submission_form_preserves_wire_fields
run_filter rufin-core auth_urls_preserve_existing_endpoints
run_filter rufin-core submission_errors_keep_credentials_separate_from_retry_and_rejection
run_filter ui freequency_cache_
run_filter ui cache_reuses_one_texture_and_evicts_by_owned_bytes
run_filter ui count_limit_does_not_preempt_the_budget_for_real_cover_sizes
run_filter ui arbitrary_cache_operations_preserve_bounds
run_filter ui freequency_peak_meter_
run_filter windows-updater freequency_update_release_
run_filter windows-updater freequency_update_cache_
run_filter windows-updater installed_layout_requires_the_canonical_root_and_uninstaller
run_filter rufin-core freequency_release_history_
run_filter rufin-core freequency_export_
run_filter rufin-core freequency_update_backend_
run_filter rufin-core freequency_release_scheduler_

for package in "${packages[@]}"; do
  started="$SECONDS"
  features=()
  if [[ "$package" == windows-updater ]]; then
    features=(--no-default-features --features windows-update-candidate)
  fi
  listing="$(cargo test --locked --release -p "$package" --lib "${features[@]}" -- --list)"
  printf '%s\n' "$listing"
  # Reject any stale filter before executing a single test from this package.
  while IFS= read -r filter; do
    [[ -n "$filter" ]] || continue
    if ! grep -E ':[[:space:]]+test$' <<< "$listing" | grep -F -- "$filter" > /dev/null; then
      echo "No test found: $package / $filter" >&2
      exit 4
    fi
  done <<< "${filters[$package]}"
  while IFS= read -r filter; do
    [[ -n "$filter" ]] || continue
    cargo test --locked --release -p "$package" --lib "${features[@]}" "$filter"
  done <<< "${filters[$package]}"
  printf 'Regression package %s: %ss\n' "$package" "$((SECONDS - started))"
done
# Independently verify the default, std-only handshake configuration. No
# candidate feature may be present here, even if it was tested above.
handshake="relaunch_protocol_accepts_only_owned_status_messages"
listing="$(cargo test --locked --release -p windows-updater --lib --no-default-features -- --list)"
printf '%s\n' "$listing"
if ! grep -E ':[[:space:]]+test$' <<< "$listing" | grep -F -- "$handshake" >/dev/null; then
  echo 'No default-build restart handshake test found.' >&2
  exit 4
fi
if grep -E 'candidate::tests::|freequency_update_release_' <<< "$listing"; then
  echo 'Unexpected candidate tests in the default handshake build.' >&2
  exit 5
fi
cargo test --locked --release -p windows-updater --lib --no-default-features "$handshake"
echo 'Focused Rust regression tests passed.'

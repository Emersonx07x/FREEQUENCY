use super::queue::Sequence;
use super::{PlaybackStoreWork, enqueue_queue_save, save_pending_queue};
use crate::playback::QueueSelection;
use library::{Catalog, QueueRestore};
use parking_lot::Mutex;
use playback::QueueRepeatMode;

async fn replace_queue(
    sequence: &mut Sequence,
    catalog: &Catalog,
    replacement: usize,
    count: usize,
) {
    let page = crate::playback::PlayRequest::from_input(
        library::QueueLoad::media_uris(
            (0..count).map(|index| format!("https://example.test/{replacement}/{index}")),
            library::QueueProvenance::Context {
                context_id: format!("replacement-{replacement}").into(),
                context_title: None,
                source_rank: 0,
            },
        ),
        library::QueuePlacement::Now,
    )
    .prepare(catalog, false, 0)
    .await
    .unwrap();
    sequence.add_page(page, library::QueueReorderTarget::End, true);
}

fn assert_restored_state(restored: &QueueRestore, expected: &QueueRestore) {
    assert_eq!(restored.ids, expected.ids);
    assert_eq!(restored.entries, expected.entries);
    assert_eq!(restored.ranks, expected.ranks);
    assert_eq!(restored.order, expected.order);
    assert_eq!(restored.current_index, expected.current_index);
    assert_eq!(restored.progress_millis, expected.progress_millis);
    assert_eq!(restored.repeat_mode, expected.repeat_mode);
    assert_eq!(restored.shuffled, expected.shuffled);
}

#[tokio::test]
async fn paused_queue_writer_retains_only_latest_membership_and_one_wakeup() {
    let directory = tempfile::tempdir().unwrap();
    let catalog = Catalog::open(directory.path().join("queue.sqlite3"))
        .await
        .unwrap();
    let mut sequence = Sequence::new();
    let pending = Mutex::new(None);
    let (sender, work) = async_channel::unbounded();

    for replacement in 0..12 {
        replace_queue(&mut sequence, &catalog, replacement, 512).await;
        let update = sequence.take_persistence().unwrap();
        assert!(update.replace);
        enqueue_queue_save(&pending, &sender, update);

        sequence.remove(&QueueSelection::Positions(vec![511]));
        let update = sequence.take_persistence().unwrap();
        assert!(!update.replace);
        assert_eq!(update.removed.len(), 1);
        assert!(update.entries.is_empty());
        enqueue_queue_save(&pending, &sender, update);

        assert_eq!(work.len(), 1, "a pending save needs only one Store wakeup");
        let pending = pending.lock();
        let update = pending.as_ref().unwrap();
        assert_eq!(update.entries.len(), 511);
        let current = sequence.snapshot();
        assert!(
            update
                .entries
                .values()
                .all(|(entry, _)| current.entries.contains(entry)),
            "superseded membership must not remain in pending Store work"
        );
    }

    let expected = sequence.snapshot();
    assert!(matches!(
        work.try_recv().unwrap(),
        PlaybackStoreWork::Settings
    ));
    save_pending_queue(&catalog, &pending, &mut None)
        .await
        .unwrap();
    assert!(pending.lock().is_none());
    assert!(work.is_empty());
    assert_restored_state(&catalog.restore_queue(false).await.unwrap(), &expected);
}

#[tokio::test]
async fn queue_save_coalesces_membership_order_and_latest_scalar_state() {
    let directory = tempfile::tempdir().unwrap();
    let catalog = Catalog::open(directory.path().join("queue.sqlite3"))
        .await
        .unwrap();
    let mut sequence = Sequence::new();
    let pending = Mutex::new(None);
    let (sender, work) = async_channel::unbounded();

    replace_queue(&mut sequence, &catalog, 0, 24).await;
    let membership = sequence.take_persistence().unwrap();
    assert!(membership.replace);
    enqueue_queue_save(&pending, &sender, membership);

    sequence.shuffle(true, 19);
    let update = sequence.take_persistence().unwrap();
    assert_eq!(update.entries.len(), 24);
    assert!(
        update
            .entries
            .values()
            .all(|(_, rank)| rank.shuffle.is_some())
    );
    enqueue_queue_save(&pending, &sender, update);

    sequence.advance_index(false);
    sequence.set_repeat_mode(QueueRepeatMode::All);
    let update = sequence.take_persistence().unwrap();
    assert!(update.entries.is_empty());
    enqueue_queue_save(&pending, &sender, update);

    sequence.set_progress_millis(42_000);
    sequence.persist_state();
    enqueue_queue_save(&pending, &sender, sequence.take_persistence().unwrap());
    assert_eq!(work.len(), 1);
    {
        let pending = pending.lock();
        let update = pending.as_ref().unwrap();
        assert!(update.replace);
        assert_eq!(update.current_index, Some(1));
        assert_eq!(update.progress_millis, 42_000);
        assert_eq!(update.repeat_mode, QueueRepeatMode::All);
        assert!(update.shuffled);
    }
    let expected = sequence.snapshot();
    assert!(matches!(
        work.try_recv().unwrap(),
        PlaybackStoreWork::Settings
    ));
    save_pending_queue(&catalog, &pending, &mut None)
        .await
        .unwrap();
    assert_restored_state(&catalog.restore_queue(false).await.unwrap(), &expected);

    sequence.shuffle(false, 0);
    enqueue_queue_save(&pending, &sender, sequence.take_persistence().unwrap());
    sequence.set_repeat_mode(QueueRepeatMode::One);
    enqueue_queue_save(&pending, &sender, sequence.take_persistence().unwrap());
    {
        let pending = pending.lock();
        let update = pending.as_ref().unwrap();
        assert!(!update.replace);
        assert!(update.entries.is_empty());
        assert!(update.unshuffled);
    }
    let expected = sequence.snapshot();
    assert_eq!(work.len(), 1);
    assert!(matches!(
        work.try_recv().unwrap(),
        PlaybackStoreWork::Settings
    ));
    save_pending_queue(&catalog, &pending, &mut None)
        .await
        .unwrap();
    assert_restored_state(&catalog.restore_queue(false).await.unwrap(), &expected);

    sequence.set_progress_millis(43_000);
    sequence.persist_state();
    let update = sequence.take_persistence().unwrap();
    assert!(update.entries.is_empty());
    let expected = sequence.snapshot();
    enqueue_queue_save(&pending, &sender, update);
    assert!(matches!(
        work.try_recv().unwrap(),
        PlaybackStoreWork::Settings
    ));
    save_pending_queue(&catalog, &pending, &mut None)
        .await
        .unwrap();
    assert_restored_state(&catalog.restore_queue(false).await.unwrap(), &expected);
    assert!(work.is_empty());

    let mut failed = None;
    let later = catalog
        .queue_entries(
            library::QueueLoad::media_uris(
                ["failed", "later"].map(|suffix| format!("https://example.test/{suffix}")),
                playback::QueueProvenance::Manual,
            ),
            None,
        )
        .await
        .unwrap();
    catalog.clone().close().await.unwrap();
    for (index, entry) in later.entries.into_iter().enumerate() {
        sequence.add_page(
            super::commands::QueueBatch {
                entries: vec![entry],
                rows: Vec::new(),
                current_index: 0,
                shuffle: None,
            },
            library::QueueReorderTarget::End,
            false,
        );
        enqueue_queue_save(&pending, &sender, sequence.take_persistence().unwrap());
        if index == 0 {
            assert!(
                save_pending_queue(&catalog, &pending, &mut failed)
                    .await
                    .is_err()
            );
            assert!(failed.is_some());
        }
    }
    let reopened = Catalog::open(directory.path().join("queue.sqlite3"))
        .await
        .unwrap();
    save_pending_queue(&reopened, &pending, &mut failed)
        .await
        .unwrap();
    assert!(failed.is_none());
    assert_restored_state(
        &reopened.restore_queue(false).await.unwrap(),
        &sequence.snapshot(),
    );
}

async fn tune_test_station(sequence: &mut Sequence, catalog: &Catalog, station: usize) {
    let page = crate::playback::PlayRequest::from_input(
        library::QueueLoad::media_uris(
            [library::station_media_uri(&format!(
                "https://radio.example.test/{station}"
            ))],
            library::QueueProvenance::Manual,
        ),
        library::QueuePlacement::Replace { anchor_index: 0 },
    )
    .prepare(catalog, false, 0)
    .await
    .unwrap();
    sequence.add_page(page, library::QueueReorderTarget::End, true);
}

#[tokio::test]
async fn freequency_radio_queue_unplayed_music_survives_history_limit_and_restart() {
    const HISTORY_LIMIT: usize = 20;
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("queue.sqlite3");
    let catalog = Catalog::open(path.clone()).await.unwrap();
    let mut sequence = Sequence::new();
    let page = crate::playback::PlayRequest::from_input(
        library::QueueLoad::media_uris(
            ["https://example.test/a", "https://example.test/b", "https://example.test/a"]
                .map(str::to_owned),
            library::QueueProvenance::Manual,
        ),
        library::QueuePlacement::Replace { anchor_index: 0 },
    )
    .prepare(&catalog, false, 0)
    .await
    .unwrap();
    sequence.add_page(page, library::QueueReorderTarget::End, true);
    sequence.shuffle(true, 19);
    sequence.advance_index(false);
    sequence.set_repeat_mode(QueueRepeatMode::All);
    sequence.set_progress_millis(42_000);
    sequence.persist_state();
    let expected = sequence.snapshot();
    assert!(!expected.played);
    assert_eq!(expected.entries.len(), 3);
    // The first explicit tune and prior unsaved music share one Store transaction.
    tune_test_station(&mut sequence, &catalog, 0).await;
    let update = sequence.take_persistence().unwrap();
    assert!(update.station_tune);
    catalog.apply_queue_update(&update).await.unwrap();
    let history = catalog.queue_history().await.unwrap();
    assert_eq!(history.len(), 1);
    let music = history[0].key;
    assert_restored_state(&catalog.past_queue(music).await.unwrap(), &expected);
    // Repeated played stations exercise both retirement and bounded eviction.
    for station in 1..=HISTORY_LIMIT + 3 {
        sequence.mark_played();
        tune_test_station(&mut sequence, &catalog, station).await;
        catalog
            .apply_queue_update(&sequence.take_persistence().unwrap())
            .await
            .unwrap();
    }
    drop(catalog);
    let reopened = Catalog::open(path).await.unwrap();
    let history = reopened.queue_history().await.unwrap();
    assert_eq!(history.len(), HISTORY_LIMIT);
    assert!(history.iter().any(|queue| queue.key == music));
    let stations = crate::stations::station_history(&reopened).await.unwrap();
    assert_eq!(stations.len(), HISTORY_LIMIT - 1);
    assert!(stations.iter().all(|queue| queue.key != music));
    let restored = reopened.past_queue(music).await.unwrap();
    assert_restored_state(&restored, &expected);
    assert!(!restored.played);
    assert_eq!(reopened.restore_queue(false).await.unwrap().entries.len(), 1);
}

#[tokio::test]
async fn freequency_radio_queue_transition_survives_coalesced_append() {
    let directory = tempfile::tempdir().unwrap();
    let catalog = Catalog::open(directory.path().join("queue.sqlite3"))
        .await
        .unwrap();
    let mut sequence = Sequence::new();
    replace_queue(&mut sequence, &catalog, 0, 3).await;
    let expected = sequence.snapshot();
    // Coalescing can grow the station queue before it is written.
    let mut previous = sequence.take_persistence().unwrap();
    tune_test_station(&mut sequence, &catalog, 0).await;
    let page = crate::playback::PlayRequest::from_input(
        library::QueueLoad::media_uris(
            ["https://example.test/added".to_owned()],
            library::QueueProvenance::Manual,
        ),
        library::QueuePlacement::End,
    )
    .prepare(&catalog, false, 0)
    .await
    .unwrap();
    sequence.add_page(page, library::QueueReorderTarget::End, false);
    // Exercise QueueUpdate coalescing separately from the playback worker channel.
    previous.coalesce(sequence.take_persistence().unwrap());
    assert!(previous.station_tune);
    assert_eq!(previous.entries.len(), 2);
    catalog.apply_queue_update(&previous).await.unwrap();
    let history = catalog.queue_history().await.unwrap();
    assert_eq!(history.len(), 1);
    assert_restored_state(&catalog.past_queue(history[0].key).await.unwrap(), &expected);
}

#[tokio::test]
async fn freequency_radio_queue_direct_save_and_ordinary_replacement() {
    let directory = tempfile::tempdir().unwrap();
    let catalog = Catalog::open(directory.path().join("queue.sqlite3"))
        .await
        .unwrap();
    let mut sequence = Sequence::new();
    replace_queue(&mut sequence, &catalog, 0, 2).await;
    catalog.save_queue(&sequence.snapshot()).await.unwrap();
    replace_queue(&mut sequence, &catalog, 1, 3).await;
    let expected = sequence.snapshot();
    catalog.save_queue(&expected).await.unwrap();
    assert!(catalog.queue_history().await.unwrap().is_empty());
    // Direct save has no station_tune marker, so it must recognize the URI.
    tune_test_station(&mut sequence, &catalog, 0).await;
    catalog.save_queue(&sequence.snapshot()).await.unwrap();
    let history = catalog.queue_history().await.unwrap();
    assert_eq!(history.len(), 1);
    let restored = catalog.past_queue(history[0].key).await.unwrap();
    assert_restored_state(&restored, &expected);
    assert!(!restored.played);
}

#[tokio::test]
async fn freequency_radio_queue_history_consumed_only_with_replacement_saved() {
    let directory = tempfile::tempdir().unwrap();
    let catalog = Catalog::open(directory.path().join("queue.sqlite3"))
        .await
        .unwrap();
    let mut sequence = Sequence::new();
    replace_queue(&mut sequence, &catalog, 0, 4).await;
    let expected = sequence.snapshot();
    tune_test_station(&mut sequence, &catalog, 0).await;
    catalog.apply_queue_update(&sequence.take_persistence().unwrap()).await.unwrap();
    let key = catalog.queue_history().await.unwrap()[0].key;
    let mut restored = Sequence::from_window(
        catalog.past_queue(key).await.unwrap(), sequence.revision() + 1, sequence.next_id(),
    ).unwrap();
    restored.persist_membership(Some(sequence.stopped()));
    restored.consume_restored_history(key);
    let update = restored.take_persistence().unwrap();
    assert_eq!(update.restored_history, Some(key));
    // Until the replacement is committed, the old history is still recoverable.
    assert_restored_state(&catalog.past_queue(key).await.unwrap(), &expected);
    catalog.apply_queue_update(&update).await.unwrap();
    assert!(!catalog.queue_history().await.unwrap().iter().any(|row| row.key == key));
    assert_restored_state(&catalog.restore_queue(false).await.unwrap(), &expected);
}

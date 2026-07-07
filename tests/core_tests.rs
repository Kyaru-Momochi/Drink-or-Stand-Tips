use std::fs;
use std::time::{Duration, Instant};

use drink_tips::assets::{app_icon_ico, select_icon_image};
use drink_tips::config::{load_or_create_config, AppConfig};
use drink_tips::popup_model::{popup_layout, PopupMotion, RectI, FLOAT_TIMER_MS};
use drink_tips::scheduler::{ReminderKind, ReminderTimers};

#[test]
fn default_config_matches_product_defaults() {
    let cfg = AppConfig::default();

    assert!(cfg.water_enabled);
    assert!(cfg.stand_enabled);
    assert_eq!(cfg.water_interval_minutes, 30);
    assert_eq!(cfg.stand_interval_minutes, 60);
    assert_eq!(cfg.water_message, "该喝水了");
    assert_eq!(cfg.stand_message, "该站起来活动一下了");
    assert_eq!(cfg.popup_width, 320);
    assert_eq!(cfg.popup_height, 160);
    assert_eq!(cfg.float_speed, 4);
    assert!(!cfg.start_on_login);
}

#[test]
fn missing_config_is_created_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");

    let cfg = load_or_create_config(&path).unwrap();

    assert_eq!(cfg, AppConfig::default());
    assert!(path.exists());

    let saved = fs::read_to_string(path).unwrap();
    assert!(saved.contains("\"water_interval_minutes\": 30"));
}

#[test]
fn corrupt_config_is_backed_up_and_replaced_with_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    fs::write(&path, "{not json").unwrap();

    let cfg = load_or_create_config(&path).unwrap();

    assert_eq!(cfg, AppConfig::default());
    assert!(path.with_extension("json.bak").exists());

    let saved = fs::read_to_string(path).unwrap();
    assert!(saved.contains("\"stand_interval_minutes\": 60"));
}

#[test]
fn timers_trigger_independently_and_reset_from_close_time() {
    let now = Instant::now();
    let mut cfg = AppConfig::default();
    cfg.water_interval_minutes = 1;
    cfg.stand_interval_minutes = 2;

    let mut timers = ReminderTimers::new(&cfg, now);

    assert_eq!(
        timers.due(now + Duration::from_secs(59)),
        Vec::<ReminderKind>::new()
    );
    assert_eq!(
        timers.due(now + Duration::from_secs(60)),
        vec![ReminderKind::Water]
    );
    assert_eq!(
        timers.due(now + Duration::from_secs(120)),
        vec![ReminderKind::Stand]
    );

    let closed_at = now + Duration::from_secs(150);
    timers.close(ReminderKind::Water, &cfg, closed_at);

    assert_eq!(
        timers.due(closed_at + Duration::from_secs(59)),
        Vec::<ReminderKind>::new()
    );
    assert_eq!(
        timers.due(closed_at + Duration::from_secs(60)),
        vec![ReminderKind::Water]
    );
}

#[test]
fn disabled_reminders_do_not_trigger_after_reconfigure() {
    let now = Instant::now();
    let mut cfg = AppConfig::default();
    cfg.water_interval_minutes = 1;
    cfg.stand_interval_minutes = 1;

    let mut timers = ReminderTimers::new(&cfg, now);

    cfg.water_enabled = false;
    timers.reconfigure(&cfg, now + Duration::from_secs(10));

    assert_eq!(
        timers.due(now + Duration::from_secs(70)),
        vec![ReminderKind::Stand]
    );
}

#[test]
fn app_icon_is_embedded_as_ico_bytes() {
    let icon = app_icon_ico();

    assert!(icon.len() > 6);
    assert_eq!(&icon[0..4], &[0, 0, 1, 0]);
}

#[test]
fn app_icon_exposes_a_runtime_icon_image() {
    let image = select_icon_image(app_icon_ico(), 32).unwrap();

    assert!(image.starts_with(&[137, 80, 78, 71]));
}

#[test]
fn popup_motion_uses_a_smoother_timer_interval() {
    assert!(FLOAT_TIMER_MS <= 16);
}

#[test]
fn popup_motion_pauses_while_pointer_is_inside_window() {
    let work = RectI::new(0, 0, 800, 600);
    let mut motion = PopupMotion::new(100, 100, 320, 160, 4);

    let pos = motion.advance(work, FLOAT_TIMER_MS, Some((120, 120)));

    assert_eq!(pos, (100, 100));
}

#[test]
fn popup_layout_has_equal_side_margins_and_button_stays_inside_client_area() {
    let layout = popup_layout(300, 112);

    assert_eq!(layout.message.left, 20);
    assert_eq!(300 - layout.message.right, 20);
    assert!(layout.button.bottom <= 112 - 16);
    assert!(layout.button.left >= 20);
    assert!(layout.button.right <= 300 - 20);
}

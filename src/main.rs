#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use std::{
    fs,
    thread::{self, JoinHandle},
    time::Duration,
};

use eframe::egui::{self, Color32, Pos2, Rect, Stroke, Vec2};
use hidapi::{HidApi, HidDevice};
use serde::{Deserialize, Serialize};

const DEVICE_VID: u16 = 0x2972;
const DEVICE_PID: u16 = 0x0126;
const DEVICE_PID_UAC1: u16 = 0x0127;

fn is_melody(info: &hidapi::DeviceInfo) -> bool {
    info.vendor_id() == DEVICE_VID
        && (info.product_id() == DEVICE_PID || info.product_id() == DEVICE_PID_UAC1)
}
const REPORT_ID: u8 = 7;
const REPORT_LENGTH: usize = 64;
const USER_SLOTS: [u8; 3] = [160, 161, 162];
const TYPE_NAMES: [&str; 7] = [
    "Peak",
    "Low Shelf",
    "High Shelf",
    "Band Pass",
    "Low Pass",
    "High Pass",
    "All Pass",
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
struct Band {
    index: usize,
    #[serde(rename = "type")]
    filter_type: usize,
    freq: u32,
    gain: f64,
    q: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Preset {
    device: String,
    #[serde(rename = "globalGain")]
    global_gain: f64,
    bands: Vec<Band>,
}

#[derive(Debug)]
struct DeviceState {
    firmware: String,
    slot: i32,
    global_gain: f64,
    bands: Vec<Band>,
}

#[derive(Clone, Copy, PartialEq)]
enum Lang { Vi, En }

#[derive(Clone, Copy, PartialEq)]
enum Tab { Peq, Config, About }

#[derive(Clone, Copy, PartialEq)]
enum PeqDevice { Melody, Disc }

#[derive(Clone, Default)]
struct DiscConfig {
    volume: u16,
    gain_high: bool,
    filter: u16,
    balance: i16,
    dre: bool,
    spdif: bool,
    work_mode: u16,
}

#[derive(Clone, Default)]
struct DacConfig {
    volume_max: u8,
    volume: u8,
    dac_filter: u8,
    gain_high: bool,
    coaxial: bool,
    uac: u8,
    hid_mode: u8,
    dre: bool,
    class_h: bool,
    balance: i16,
    led: bool,
    mic: bool,
}

struct MelodyControlApp {
    lang: Lang,
    bands: Vec<Band>,
    global_gain: f64,
    device_info: String,
    status: String,
    read_job: Option<JoinHandle<Result<DeviceState, String>>>,
    write_job: Option<JoinHandle<Result<DeviceState, String>>>,
    user_slot: u8,
    confirm_write: bool,
    live_preview: bool,
    last_live_bands: Vec<Band>,
    last_live_gain: f64,
    snapshot_bands: Vec<Band>,
    snapshot_gain: f64,
    live_job: Option<JoinHandle<Result<(), String>>>,
    tab: Tab,
    config: Option<DacConfig>,
    config_job: Option<JoinHandle<Result<DacConfig, String>>>,
    disc_ip: String,
    disc_info: Option<String>,
    disc_job: Option<JoinHandle<Result<(String, Vec<Band>, f64), String>>>,
    disc_bands: Vec<Band>,
    disc_snapshot: Vec<Band>,
    disc_write_job: Option<JoinHandle<Result<(), String>>>,
    disc_eq: u16,
    disc_master: f64,
    drag_band: Option<usize>,
    accent_index: usize,
    disc_config: Option<DiscConfig>,
    disc_config_job: Option<JoinHandle<Result<DiscConfig, String>>>,
    peq_device: PeqDevice,
    disc_write_queued: bool,
    auto_detected: bool,
}

impl Default for MelodyControlApp {
    fn default() -> Self {
        Self {
            lang: Lang::Vi,
            bands: (0..10)
                .map(|index| Band {
                    index,
                    filter_type: 0,
                    freq: 1000,
                    gain: 0.0,
                    q: 1.0,
                })
                .collect(),
            global_gain: 0.0,
            device_info: "Đang kết nối".to_owned(),
            status: "Đang đọc từ DAC...".to_owned(),
            read_job: Some(thread::spawn(read_device)),
            write_job: None,
            user_slot: USER_SLOTS[0],
            confirm_write: false,
            live_preview: true,
            last_live_bands: Vec::new(),
            last_live_gain: 0.0,
            snapshot_bands: Vec::new(),
            snapshot_gain: 0.0,
            live_job: None,
            tab: Tab::Peq,
            config: None,
            config_job: None,
            disc_ip: "192.168.1.100".to_owned(),
            disc_info: None,
            disc_job: None,
            disc_bands: Vec::new(),
            disc_snapshot: Vec::new(),
            disc_write_job: None,
            disc_eq: 160,
            disc_master: 0.0,
            drag_band: None,
            accent_index: 0,
            disc_config: None,
            disc_config_job: None,
            peq_device: PeqDevice::Melody,
            disc_write_queued: false,
            auto_detected: false,
        }
    }
}

impl eframe::App for MelodyControlApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.auto_detected {
            self.auto_detected = true;
            let melody_present = HidApi::new()
                .map(|api| api.device_list().any(is_melody))
                .unwrap_or(false);
            if !melody_present {
                self.peq_device = PeqDevice::Disc;
                let ip = self.disc_ip.clone();
                self.disc_info =
                    Some(self.t("Đang đọc DISC...", "Reading DISC...").to_owned());
                self.disc_job = Some(thread::spawn(move || disc_read(&ip)));
            }
        }
        ui.ctx().set_zoom_factor(1.0);
        ui.style_mut().visuals.selection.bg_fill = self.accent();
        ui.style_mut().visuals.selection.stroke =
            Stroke::new(1.0, self.accent());
        self.finish_read_if_ready();
        self.finish_write_if_ready();
        let ctx = ui.ctx().clone();
        self.dispatch_live_preview(&ctx);
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 14,
                right: 10,
                top: 4,
                bottom: 4,
            })
            .show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.heading("FiiO Support");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(10.0);
                for (index, (name, color)) in ACCENTS.iter().enumerate() {
                    let stroke = if self.accent_index == index {
                        Stroke::new(2.0, Color32::WHITE)
                    } else {
                        Stroke::new(1.0, Color32::from_rgb(90, 90, 100))
                    };
                    if ui
                        .add(
                            egui::Button::new("")
                                .fill(*color)
                                .stroke(stroke)
                                .min_size(egui::vec2(18.0, 18.0)),
                        )
                        .on_hover_text(*name)
                        .clicked()
                    {
                        self.accent_index = index;
                        save_settings(self);
                    }
                }
                ui.separator();
                for (lang, label) in [(Lang::En, "EN"), (Lang::Vi, "VI")] {
                    let fill = if self.lang == lang {
                        Color32::from_rgb(74, 74, 86)
                    } else {
                        Color32::from_rgb(38, 38, 44)
                    };
                    if ui.add(egui::Button::new(label).fill(fill).stroke(Stroke::new(1.0, self.accent()))).clicked() {
                        self.lang = lang;
                        save_settings(self);
                    }
                }
                ui.separator();
                let read_label = if self.read_job.is_some() {
                    self.t("Đang đọc...", "Reading...")
                } else {
                    self.t("Đọc từ DAC", "Read from DAC")
                };
                if ui
                    .add_enabled(
                        self.read_job.is_none() && self.write_job.is_none(),
                        egui::Button::new(read_label),
                    )
                    .clicked()
                {
                    self.start_read();
                }
            });
        });
        ui.separator();
        ui.horizontal(|ui| {
            for (tab, label) in [
                (Tab::Peq, "●  PEQ"),
                (Tab::Config, self.t("●  Cấu hình DAC", "●  DAC settings")),
                (Tab::About, self.t("●  Giới thiệu", "●  About")),
            ] {
                let fill = if self.tab == tab {
                    Color32::from_rgb(74, 74, 86)
                } else {
                    Color32::from_rgb(38, 38, 44)
                };
                if ui
                    .add(
                        egui::Button::new(label)
                            .fill(fill)
                            .stroke(Stroke::new(1.0, self.accent())),
                    )
                    .clicked()
                {
                    self.tab = tab;
                    if tab == Tab::Config && self.config_job.is_none() {
                        self.config_job = Some(thread::spawn(read_config));
                    }
                }
            }
        });
        ui.separator();
        if self.tab == Tab::About {
            self.draw_about(ui);
            return;
        }
        if self.tab == Tab::Config {
            self.draw_config(ui);
            return;
        }
        ui.horizontal(|ui| {
            ui.label(self.t("DAC muốn đọc:", "DAC to read:"));
            let previous = self.peq_device;
            egui::ComboBox::from_id_salt("peq_device")
                .selected_text(match self.peq_device {
                    PeqDevice::Melody => "SNOWSKY Melody (USB)",
                    PeqDevice::Disc => "SNOWSKY DISC (LAN)",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.peq_device, PeqDevice::Melody, "SNOWSKY Melody (USB)");
                    ui.selectable_value(&mut self.peq_device, PeqDevice::Disc, "SNOWSKY DISC (LAN)");
                });
            if self.peq_device != previous {
                if self.peq_device == PeqDevice::Disc && self.disc_job.is_none() {
                    let ip = self.disc_ip.clone();
                    self.disc_info =
                        Some(self.t("Đang đọc DISC...", "Reading DISC...").to_owned());
                    self.disc_job = Some(thread::spawn(move || disc_read(&ip)));
                }
                if self.peq_device == PeqDevice::Melody {
                    self.start_read();
                }
            }
        });
        ui.separator();
        if self.peq_device == PeqDevice::Disc {
            self.draw_disc(ui);
        } else {
        egui::ScrollArea::vertical().show(ui, |ui| {
            self.draw_chart(ui);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.label("Global gain (dB)");
                ui.add(
                    egui::DragValue::new(&mut self.global_gain)
                        .range(-12.0..=12.0)
                        .speed(0.1)
                        .fixed_decimals(1),
                );
                ui.separator();
                ui.label(self.t("Slot USER (chọn để đọc profile)", "USER slot (select to read profile)"));
                let previous_slot = self.user_slot;
                egui::ComboBox::from_id_salt("melody_user_slot")
                    .selected_text(user_slot_name(self.user_slot))
                    .show_ui(ui, |ui| {
                        for (slot, name) in USER_SLOTS.iter().zip(["USER1", "USER2", "USER3"]) {
                            ui.selectable_value(&mut self.user_slot, *slot, name);
                        }
                    });
                if self.user_slot != previous_slot
                    && self.read_job.is_none()
                    && self.write_job.is_none()
                {
                    let slot = self.user_slot;
                    self.status = format!("Đang chuyển DAC sang {} và đọc profile...", user_slot_name(slot));
                    self.read_job = Some(thread::spawn(move || select_and_read_device(slot)));
                }
                let can_write = self.read_job.is_none() && self.write_job.is_none();
                if ui
                    .add_enabled(can_write, egui::Button::new(self.t("Ghi vào DAC", "Write to DAC")))
                    .clicked()
                {
                    self.confirm_write = true;
                }
                if ui
                    .add_enabled(
                        !self.snapshot_bands.is_empty(),
                        egui::Button::new(self.t("Reset về trước khi chỉnh", "Reset to before editing")),
                    )
                    .clicked()
                {
                    self.bands = self.snapshot_bands.clone();
                    self.global_gain = self.snapshot_gain;
                    self.status = self
                        .t(
                            "Đã reset về thông số trước khi chỉnh.",
                            "Reset to the values from before editing.",
                        )
                        .to_owned();
                }
                if ui.button(self.t("Lưu preset JSON", "Save preset JSON")).clicked() {
                    self.save_preset();
                }
                if ui.button(self.t("Mở preset JSON", "Open preset JSON")).clicked() {
                    self.load_preset();
                }
            });
            ui.horizontal(|ui| {
                let live_label = self.t("Nghe thử trực tiếp khi kéo (lưu luôn vào slot đang chọn)", "Live preview while dragging (saves to selected slot)");
                ui.checkbox(&mut self.live_preview, live_label);
                ui.label(self.t("Global gain trên Melody được lưu theo bước 1 dB.", "Global gain on Melody is stored in 1 dB steps."));
            });

            if self.confirm_write {
                ui.group(|ui| {
                    ui.colored_label(
                        Color32::YELLOW,
                        self.t(
                            "Ghi 10 band và gain vào {slot}, thay thế EQ đang lưu ở slot này?",
                            "Write 10 bands and gain to {slot}, replacing the EQ stored in this slot?",
                        )
                        .replace("{slot}", user_slot_name(self.user_slot)),
                    );
                    ui.horizontal(|ui| {
                        if ui.button(self.t("Xác nhận ghi", "Confirm write")).clicked() {
                            self.start_write();
                        }
                        if ui.button(self.t("Hủy", "Cancel")).clicked() {
                            self.confirm_write = false;
                        }
                    });
                });
            }

            ui.add_space(10.0);
            let column_width = ((ui.available_width() - 180.0) / 10.0).clamp(56.0, 280.0);
            let slider_height = (ui.available_height() * 0.38).clamp(90.0, 460.0);
            let gain_label = self.t("Gain (dB)", "Gain (dB)");
            let freq_label = self.t("Tần số (Hz)", "Frequency (Hz)");
            ui.spacing_mut().slider_width = slider_height;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.strong("Global");
                    ui.add(
                        egui::Slider::new(&mut self.global_gain, -12.0..=12.0)
                            .orientation(egui::SliderOrientation::Vertical)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    ui.label(format!("{:.1} dB", self.global_gain));
                });
                ui.separator();
                for band in &mut self.bands {
                    ui.vertical(|ui| {
                        ui.set_width(column_width);
                        ui.strong(format!("Band {}", band.index + 1));
                        egui::ComboBox::from_id_salt(("filter_type", band.index))
                            .selected_text(TYPE_NAMES[band.filter_type])
                            .width(column_width - 4.0)
                            .show_ui(ui, |ui| {
                                for (index, name) in TYPE_NAMES.iter().enumerate() {
                                    ui.selectable_value(&mut band.filter_type, index, *name);
                                }
                            });
                        ui.add(
                            egui::Slider::new(&mut band.gain, -12.0..=12.0)
                                .orientation(egui::SliderOrientation::Vertical)
                                .show_value(false)
                            .trailing_fill(true),
                        );
                        ui.label(gain_label);
                        ui.add(
                            egui::DragValue::new(&mut band.gain)
                                .range(-12.0..=12.0)
                                .speed(0.1)
                                .fixed_decimals(1),
                        );
                        ui.label(freq_label);
                        ui.add(
                            egui::DragValue::new(&mut band.freq)
                                .range(20..=20_000)
                                .speed(1),
                        );
                        ui.label("Q");
                        ui.add(
                            egui::DragValue::new(&mut band.q)
                                .range(0.1..=10.0)
                                .speed(0.01)
                                .fixed_decimals(2),
                        );
                    });
                }
            });

            ui.add_space(12.0);
            ui.group(|ui| {
                ui.strong(self.t("Ghi trực tiếp lên DAC", "Write directly to DAC"));
                ui.label(
                    self.t(
                        "Chọn USER1–USER3 rồi xác nhận để ghi PEQ. Ứng dụng đọc lại cấu hình sau khi lưu; preset JSON vẫn chỉ lưu trên máy.",
                        "Pick USER1-USER3 and confirm to write the PEQ. The app reads the configuration back after saving; JSON presets stay on this computer.",
                    ),
                );
            });
        });
        }
        ui.separator();
        ui.label(match self.status.as_str() {
                "Không thấy SNOWSKY Melody. Kiểm tra cáp USB rồi thử lại." => self.t(
                    "Không thấy SNOWSKY Melody. Kiểm tra cáp USB rồi thử lại.",
                    "SNOWSKY Melody not found. Check the USB cable and try again.",
                ),
                other => other,
            });

        if self.read_job.is_some() || self.write_job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
            });
    }
}

const ACCENTS: [(&str, Color32); 5] = [
    ("Hồng", Color32::from_rgb(255, 90, 120)),
    ("Mint", Color32::from_rgb(80, 230, 180)),
    ("Vàng", Color32::from_rgb(255, 200, 60)),
    ("Teal", Color32::from_rgb(0, 190, 200)),
    ("Tím", Color32::from_rgb(170, 120, 255)),
];

impl MelodyControlApp {
    fn accent(&self) -> Color32 {
        ACCENTS[self.accent_index.min(ACCENTS.len() - 1)].1
    }

    fn t<'a>(&self, vi: &'a str, en: &'a str) -> &'a str {
        match self.lang { Lang::Vi => vi, Lang::En => en }
    }

    fn start_read(&mut self) {
        self.status = "Đang đọc từ DAC...".to_owned();
        self.device_info = "Đang kết nối".to_owned();
        self.read_job = Some(thread::spawn(read_device));
    }

    fn finish_read_if_ready(&mut self) {
        let is_finished = self.read_job.as_ref().is_some_and(JoinHandle::is_finished);
        if !is_finished {
            return;
        }

        let Some(job) = self.read_job.take() else {
            return;
        };
        match job.join() {
            Ok(Ok(state)) => {
                self.device_info = format!(
                    "Firmware {}  •  Slot {}  •  {} band PEQ  •  offline",
                    state.firmware,
                    state.slot,
                    state.bands.len()
                );
                self.global_gain = state.global_gain.clamp(-12.0, 12.0);
                self.bands = state.bands.into_iter().map(clamp_band).collect();
                self.last_live_bands = self.bands.clone();
                self.last_live_gain = self.global_gain;
                if USER_SLOTS.contains(&(state.slot as u8)) {
                    self.user_slot = state.slot as u8;
                }
                self.snapshot_bands = self.bands.clone();
                self.snapshot_gain = self.global_gain;
                self.status =
                    "Đã đọc xong. Chỉnh thử thoải mái, DAC chưa bị thay đổi gì.".to_owned();
            }
            Ok(Err(error)) => {
                self.device_info = "Chưa kết nối".to_owned();
                self.status = error;
            }
            Err(_) => {
                self.device_info = "Chưa kết nối".to_owned();
                self.status = "Tác vụ đọc DAC kết thúc bất thường.".to_owned();
            }
        }
    }

    fn dispatch_live_preview(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.live_job {
            if job.is_finished() {
                if let Some(job) = self.live_job.take() {
                    if let Ok(Err(error)) = job.join() {
                        self.status = format!("Nghe thử trực tiếp lỗi: {error}");
                    }
                }
            }
        }
        if !self.live_preview
            || self.read_job.is_some()
            || self.write_job.is_some()
            || self.live_job.is_some()
            || self.last_live_bands.is_empty()
            || (self.bands == self.last_live_bands
                && (self.global_gain - self.last_live_gain).abs() < 0.05)
        {
            return;
        }
        let changed: Vec<Band> = self
            .bands
            .iter()
            .filter(|band| self.last_live_bands.get(band.index) != Some(band))
            .cloned()
            .collect();
        let gain_changed = (self.global_gain - self.last_live_gain).abs() >= 0.05;
        if changed.is_empty() && !gain_changed {
            return;
        }
        self.last_live_bands = self.bands.clone();
        self.last_live_gain = self.global_gain;
        let gain = self.global_gain;
        let slot = self.user_slot;
        self.live_job = Some(thread::spawn(move || {
            write_live_bands(changed, gain_changed.then_some(gain), slot)
        }));
        ctx.request_repaint_after(Duration::from_millis(60));
    }

    fn choice_button(ui: &mut egui::Ui, selected: bool, label: &str, accent: Color32) -> egui::Response {
        let fill = if selected {
            Color32::from_rgb(74, 74, 86)
        } else {
            Color32::from_rgb(38, 38, 44)
        };
        ui.add(
            egui::Button::new(egui::RichText::new(label).color(Color32::WHITE))
                .fill(fill)
                .stroke(Stroke::new(
                    1.0,
                    if selected {
                        accent
                    } else {
                        Color32::from_rgb(90, 90, 100)
                    },
                )),
        )
    }

    fn draw_about(&self, ui: &mut egui::Ui) {
        ui.heading("FiiO Support");
        ui.add_space(8.0);
        ui.label(self.t(
            "Ứng dụng điều khiển DAC FiiO / SNOWSKY hoàn toàn offline, không phụ thuộc máy chủ FiiO hay kết nối internet.",
            "Offline control app for FiiO / SNOWSKY DACs, with no dependency on FiiO servers or an internet connection.",
        ));
        ui.add_space(12.0);
        ui.strong(self.t("Thiết bị hỗ trợ", "Supported devices"));
        ui.label("• SNOWSKY Melody (USB)");
        ui.label(self.t("• SNOWSKY DISC (mạng LAN nội bộ)", "• SNOWSKY DISC (local LAN)"));
        ui.add_space(12.0);
        ui.strong(self.t("Công dụng", "What it does"));
        for (vi, en) in [
            ("Đọc và chỉnh PEQ 10 band, kéo trực tiếp trên biểu đồ, nghe thử và lưu luôn vào preset USER đang chọn.", "Read and edit the 10-band PEQ, drag points on the chart, preview live and save straight into the selected USER preset."),
            ("Đọc profile thật của từng preset USER lưu trong máy.", "Read the real profile stored in each USER preset."),
            ("Chỉnh cấu hình DAC: volume, gain, DAC filter, channel balance, DRE, coaxial, work mode, LED, microphone.", "Adjust DAC settings: volume, gain, DAC filter, channel balance, DRE, coaxial, work mode, LED, microphone."),
            ("Tự nhận diện thiết bị đang cắm khi mở app.", "Auto-detects the connected device on launch."),
            ("Giao diện tiếng Việt / English, đổi màu chủ đạo theo sở thích.", "Vietnamese / English interface with selectable accent colors."),
        ] {
            ui.label(format!("• {}", self.t(vi, en)));
        }
        ui.add_space(12.0);
        ui.label(self.t(
            "Lưu ý: chỉnh PEQ là ghi đè preset USER đang chọn ngay lập tức. Dùng nút Reset để quay về giá trị trước khi chỉnh.",
            "Note: PEQ edits overwrite the selected USER preset immediately. Use Reset to return to the values from before editing.",
        ));
    }

    fn draw_disc(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.disc_write_job {
            if job.is_finished() {
                if let Some(job) = self.disc_write_job.take() {
                    match job.join() {
                        Ok(Ok(())) => {
                            self.status = self
                                .t("Đã ghi xuống DISC.", "Written to DISC.")
                                .to_owned();
                            if self.disc_write_queued {
                                self.disc_write_queued = false;
                                self.disc_write_pending();
                            }
                        }
                        Ok(Err(error)) => self.status = error,
                        Err(_) => {
                            self.status = self
                                .t("Tác vụ ghi DISC kết thúc bất thường.", "DISC write task ended unexpectedly.")
                                .to_owned()
                        }
                    }
                }
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
        }
        if let Some(job) = &self.disc_job {
            if job.is_finished() {
                if let Some(job) = self.disc_job.take() {
                    match job.join() {
                        Ok(Ok((info, bands, master))) => {
                            self.disc_master = master;
                            self.disc_info = Some(info);
                            self.disc_snapshot = bands.clone();
                            self.disc_bands = bands;
                        }
                        Ok(Err(error)) => self.disc_info = Some(error),
                        Err(_) => self.disc_info = Some("Tác vụ DISC kết thúc bất thường.".to_owned()),
                    }
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label("IP DISC (LAN):");
            ui.text_edit_singleline(&mut self.disc_ip);
            if ui.button(self.t("Đọc DISC qua LAN", "Read DISC over LAN")).clicked()
                && self.disc_job.is_none()
            {
                let ip = self.disc_ip.clone();
                self.disc_info = Some(self.t("Đang đọc DISC...", "Reading DISC...").to_owned());
                self.disc_job = Some(thread::spawn(move || disc_read(&ip)));
            }
        });
        if self.disc_job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        ui.add_space(8.0);
        if let Some(info) = &self.disc_info {
            ui.label(info);
        }
        if !self.disc_bands.is_empty() {
            let master = self.disc_master;
            let mut bands = std::mem::take(&mut self.disc_bands);
            let chart_changed = self.draw_chart_bands(ui, &mut bands, master);
            self.disc_bands = bands;
            if chart_changed {
                self.disc_write_pending();
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(self.t("Preset USER của DISC:", "DISC USER preset:"));
                let previous = self.disc_eq;
                egui::ComboBox::from_id_salt("disc_eq")
                    .selected_text(format!("USER{}", self.disc_eq - 159))
                    .show_ui(ui, |ui| {
                        for value in 160..=169u16 {
                            ui.selectable_value(
                                &mut self.disc_eq,
                                value,
                                format!("USER{}", value - 159),
                            );
                        }
                    });
                if self.disc_eq != previous && self.disc_job.is_none() {
                    let ip = self.disc_ip.clone();
                    let eq = self.disc_eq;
                    self.disc_info = Some(
                        self.t("Đang chuyển preset và đọc PEQ...", "Switching preset and reading PEQ...")
                            .to_owned(),
                    );
                    self.disc_job = Some(thread::spawn(move || {
                        disc_write_eq(&ip, eq)?;
                        thread::sleep(Duration::from_millis(600));
                        disc_read(&ip)
                    }));
                }
                if ui
                    .button(self.t("Reset về trước khi chỉnh", "Reset to before editing"))
                    .clicked()
                    && !self.disc_snapshot.is_empty()
                {
                    self.disc_bands = self.disc_snapshot.clone();
                    self.disc_write_pending();
                }
            });
            ui.add_space(8.0);
            let column_width = ((ui.available_width() - 150.0) / 10.0).clamp(56.0, 280.0);
            let slider_height = (ui.available_height() * 0.38).clamp(90.0, 460.0);
            ui.spacing_mut().slider_width = slider_height;
            let mut changed = false;
            let freq_label = self.t("Tần số (Hz)", "Frequency (Hz)");
            let mut master_changed = false;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.strong("Global");
                    let response = ui.add(
                        egui::Slider::new(&mut self.disc_master, -12.0..=12.0)
                            .orientation(egui::SliderOrientation::Vertical)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if response.drag_stopped() {
                        master_changed = true;
                    }
                    ui.label(format!("{:.1} dB", self.disc_master));
                });
                ui.separator();
                for band in &mut self.disc_bands {
                    ui.vertical(|ui| {
                        ui.set_width(column_width);
                        ui.strong(format!("Band {}", band.index + 1));
                        let response = ui.add(
                            egui::Slider::new(&mut band.gain, -12.0..=12.0)
                                .orientation(egui::SliderOrientation::Vertical)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                        if response.drag_stopped() {
                            changed = true;
                        }
                        ui.label("Gain (dB)");
                        if ui
                            .add(
                                egui::DragValue::new(&mut band.gain)
                                    .range(-12.0..=12.0)
                                    .speed(0.1)
                                    .fixed_decimals(1),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.label(freq_label);
                        if ui
                            .add(
                                egui::DragValue::new(&mut band.freq)
                                    .range(20..=20_000)
                                    .speed(1),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.label("Q");
                        if ui
                            .add(
                                egui::DragValue::new(&mut band.q)
                                    .range(0.1..=10.0)
                                    .speed(0.01)
                                    .fixed_decimals(2),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                }
            });
            if changed {
                self.disc_write_pending();
            }
            if master_changed && self.disc_write_job.is_none() {
                let ip = self.disc_ip.clone();
                let master = self.disc_master;
                self.disc_write_job =
                    Some(thread::spawn(move || disc_write_master(&ip, master)));
            }
        } else if self.disc_info.is_none() {
            ui.label(self.t(
                "DISC điều khiển qua mạng LAN (FiiO Link), không qua USB HID như Melody.",
                "DISC is controlled over LAN (FiiO Link), not USB HID like Melody.",
            ));
        }
    }

    fn disc_write_pending(&mut self) {
        if self.disc_write_job.is_some() {
            self.disc_write_queued = true;
            return;
        }
        let ip = self.disc_ip.clone();
        let bands = self.disc_bands.clone();
        self.disc_write_job = Some(thread::spawn(move || disc_write_peq(&ip, &bands)));
    }

    fn draw_config(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.t("DAC muốn đọc:", "DAC to read:"));
            let previous = self.peq_device;
            egui::ComboBox::from_id_salt("config_device")
                .selected_text(match self.peq_device {
                    PeqDevice::Melody => "SNOWSKY Melody (USB)",
                    PeqDevice::Disc => "SNOWSKY DISC (LAN)",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.peq_device, PeqDevice::Melody, "SNOWSKY Melody (USB)");
                    ui.selectable_value(&mut self.peq_device, PeqDevice::Disc, "SNOWSKY DISC (LAN)");
                });
            if self.peq_device != previous {
                if self.peq_device == PeqDevice::Disc && self.disc_config_job.is_none() {
                    let ip = self.disc_ip.clone();
                    self.disc_config_job = Some(thread::spawn(move || disc_read_config(&ip)));
                }
                if self.peq_device == PeqDevice::Melody && self.config_job.is_none() {
                    self.config_job = Some(thread::spawn(read_config));
                }
            }
        });
        ui.separator();
        if self.peq_device == PeqDevice::Disc {
            self.draw_disc_config(ui);
            return;
        }
        if let Some(job) = &self.config_job {
            if job.is_finished() {
                if let Some(job) = self.config_job.take() {
                    match job.join() {
                        Ok(Ok(config)) => {
                            self.config = Some(config);
                            self.status = self.t("Đã đọc cấu hình DAC.", "DAC settings loaded.").to_owned();
                        }
                        Ok(Err(error)) => self.status = error,
                        Err(_) => self.status = "Tác vụ đọc cấu hình kết thúc bất thường.".to_owned(),
                    }
                }
            }
        }
        if self.config_job.is_some() {
            ui.label(self.t("Đang đọc cấu hình từ DAC...", "Reading DAC settings..."));
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            return;
        }
        let Some(config) = self.config.clone() else {
            ui.strong("SNOWSKY Melody");
            if ui.button(self.t("Đọc cấu hình DAC", "Read DAC settings")).clicked() {
                self.config_job = Some(thread::spawn(read_config));
            }
            return;
        };
        let mut pending: Option<(u8, Vec<u8>)> = None;
        egui::Grid::new("dac_config").striped(true).min_col_width((ui.available_width() / 3.0 - 12.0).max(220.0)).show(ui, |ui| {
            ui.strong(self.t("Mục", "Setting"));
            ui.strong(self.t("Giá trị hiện tại", "Current value"));
            ui.strong(self.t("Đổi", "Change"));
            ui.end_row();
            ui.label("Volume");
            ui.label(format!("{} / {}", config.volume, config.volume_max));
            ui.horizontal(|ui| {
                if ui.button("-").clicked() && config.volume > 0 {
                    pending = Some((0x02, vec![config.volume - 1]));
                }
                if ui.button("+").clicked() && config.volume < 120 {
                    pending = Some((0x02, vec![config.volume + 1]));
                }
            });
            ui.end_row();
            ui.label("Gain");
            ui.label(if config.gain_high { "High gain" } else { "Low gain" });
            if ui.button(if config.gain_high { "Low gain" } else { "High gain" }).clicked() {
                pending = Some((0x05, vec![u8::from(!config.gain_high)]));
            }
            ui.end_row();
            ui.label("DAC work mode");
            ui.label(if config.class_h { "Class H" } else { "Class AB" });
            if ui.button(if config.class_h { "Class AB" } else { "Class H" }).clicked() {
                pending = Some((0x32, vec![u8::from(!config.class_h)]));
            }
            ui.end_row();
            ui.label("DAC filter");
            ui.label(format!("{}", config.dac_filter));
            ui.horizontal(|ui| {
                for value in 0..=4u8 {
                    if Self::choice_button(ui, config.dac_filter == value, &value.to_string(), self.accent()).clicked() {
                        pending = Some((0x04, vec![value]));
                    }
                }
            });
            ui.end_row();
            ui.label("Coaxial switch");
            ui.label(if config.coaxial { "Open" } else { "Close" });
            if ui.button(if config.coaxial { "Close" } else { "Open" }).clicked() {
                pending = Some((0x08, vec![u8::from(!config.coaxial)]));
            }
            ui.end_row();
            ui.label("DRE");
            ui.label(if config.dre { "Open" } else { "Close" });
            if ui.button(if config.dre { "Close" } else { "Open" }).clicked() {
                pending = Some((0x20, vec![u8::from(!config.dre)]));
            }
            ui.end_row();
            ui.label("Channel balance");
            ui.label(format!("L {} | R {}", (-config.balance).max(0), config.balance.max(0)));
            ui.horizontal(|ui| {
                if ui.button("< L").clicked() {
                    pending = Some((0x07, encode_balance((config.balance - 1).clamp(-10, 10))));
                }
                let mut balance = config.balance;
                let response = ui.add(
                    egui::Slider::new(&mut balance, -10..=10)
                        .trailing_fill(true)
                        .show_value(false),
                );
                if ui.button("R >").clicked() {
                    pending = Some((0x07, encode_balance((config.balance + 1).clamp(-10, 10))));
                }
                if response.drag_stopped() || (response.changed() && !response.dragged()) {
                    pending = Some((0x07, encode_balance(balance)));
                }
                if ui
                    .button(self.t("Auto về giữa", "Auto center"))
                    .clicked()
                {
                    pending = Some((0x07, encode_balance(0)));
                }
            });
            ui.end_row();
            ui.label("LED");
            ui.label(if config.led { "Open" } else { "Close" });
            if ui.button(if config.led { "Close" } else { "Open" }).clicked() {
                pending = Some((0x06, vec![u8::from(!config.led)]));
            }
            ui.end_row();
            ui.label("In-line microphone");
            ui.label(if config.mic { "Open" } else { "Close" });
            if ui.button(if config.mic { "Close" } else { "Open" }).clicked() {
                pending = Some((0x12, vec![u8::from(!config.mic)]));
            }
            ui.end_row();
            ui.label(self.t("UAC version (đổi bằng app điện thoại, nhận sau khi rút cắm lại)", "UAC version (change in phone app, applies after replugging)"));
            ui.label(format!("UAC {}.0", config.uac));
            ui.label(self.t("(chỉ hiển thị)", "(display only)"));
            ui.end_row();
            ui.label("HID button mode");
            ui.label(if config.hid_mode == 1 { "A" } else { "B" });
            ui.horizontal(|ui| {
                for (value, label) in [(1u8, "A"), (0u8, "B")] {
                    if Self::choice_button(ui, config.hid_mode == value, label, self.accent()).clicked() {
                        pending = Some((0x0C, vec![value]));
                    }
                }
            });
            ui.end_row();
        });
        ui.add_space(8.0);
        if ui.button(self.t("Đọc lại cấu hình", "Reload settings")).clicked() {
            self.config_job = Some(thread::spawn(read_config));
        }
        if let Some((cmd, value)) = pending {
            self.status = self.t("Đang ghi cấu hình và đọc lại...", "Writing setting and reading back...").to_owned();
            self.config_job = Some(thread::spawn(move || write_config(cmd, value)));
        }
    }

    fn draw_disc_config(&mut self, ui: &mut egui::Ui) {
        if let Some(job) = &self.disc_config_job {
            if job.is_finished() {
                if let Some(job) = self.disc_config_job.take() {
                    match job.join() {
                        Ok(Ok(config)) => self.disc_config = Some(config),
                        Ok(Err(error)) => self.status = error,
                        Err(_) => {}
                    }
                }
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
            }
        }
        ui.add_space(16.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("SNOWSKY DISC");
            ui.label("IP:");
            ui.text_edit_singleline(&mut self.disc_ip);
            if ui
                .button(self.t("Đọc cấu hình DISC", "Read DISC settings"))
                .clicked()
                && self.disc_config_job.is_none()
            {
                let ip = self.disc_ip.clone();
                self.disc_config_job = Some(thread::spawn(move || disc_read_config(&ip)));
            }
        });
        let Some(config) = self.disc_config.clone() else {
            return;
        };
        let mut pending: Option<(&str, u16)> = None;
        egui::Grid::new("disc_config").striped(true).min_col_width(220.0).show(ui, |ui| {
            ui.label("Volume");
            ui.label(format!("{} / 120", config.volume));
            ui.horizontal(|ui| {
                if ui.button("-").clicked() && config.volume > 0 {
                    pending = Some(("0502", config.volume - 1));
                }
                if ui.button("+").clicked() && config.volume < 120 {
                    pending = Some(("0502", config.volume + 1));
                }
            });
            ui.end_row();
            ui.label("Gain");
            ui.label(if config.gain_high { "High gain" } else { "Low gain" });
            if ui.button(if config.gain_high { "Low gain" } else { "High gain" }).clicked() {
                pending = Some(("0649", u16::from(!config.gain_high)));
            }
            ui.end_row();
            ui.label("DAC filter");
            ui.label(format!("{}", config.filter));
            ui.horizontal(|ui| {
                for value in 0..=5u16 {
                    if Self::choice_button(ui, config.filter == value, &value.to_string(), self.accent()).clicked() {
                        pending = Some(("0653", value + 9));
                    }
                }
            });
            ui.end_row();
            ui.label("Channel balance");
            ui.label(format!("L {} | R {}", (-config.balance).max(0), config.balance.max(0)));
            ui.horizontal(|ui| {
                if ui.button("< L").clicked() {
                    let value = (config.balance - 1).clamp(-20, 20);
                    pending = Some(("0713", if value > 0 { 0x100 + value as u16 } else { (-value) as u16 }));
                }
                let mut balance = config.balance;
                let response = ui.add(
                    egui::Slider::new(&mut balance, -20..=20)
                        .show_value(false)
                        .trailing_fill(true),
                );
                if response.drag_stopped() {
                    pending = Some(("0713", if balance > 0 { 0x100 + balance as u16 } else { (-balance) as u16 }));
                }
                if ui.button("R >").clicked() {
                    let value = (config.balance + 1).clamp(-20, 20);
                    pending = Some(("0713", if value > 0 { 0x100 + value as u16 } else { (-value) as u16 }));
                }
                if ui.button(self.t("Auto về giữa", "Auto center")).clicked() {
                    pending = Some(("0713", 0));
                }
            });
            ui.end_row();
            ui.label("DRE");
            ui.label(if config.dre { "Open" } else { "Close" });
            if ui.button(if config.dre { "Close" } else { "Open" }).clicked() {
                pending = Some(("0812", u16::from(!config.dre)));
            }
            ui.end_row();
            ui.label("Coaxial / SPDIF");
            ui.label(if config.spdif { "Open" } else { "Close" });
            if ui.button(if config.spdif { "Close" } else { "Open" }).clicked() {
                pending = Some(("0823", u16::from(!config.spdif)));
            }
            ui.end_row();
            ui.label("Work mode");
            ui.label(format!("{}", config.work_mode));
            ui.horizontal(|ui| {
                for value in [1u16, 8, 10] {
                    if Self::choice_button(ui, config.work_mode == value, &value.to_string(), self.accent()).clicked() {
                        pending = Some(("0657", value));
                    }
                }
            });
            ui.end_row();
        });
        if let Some((tag, value)) = pending {
            if self.disc_config_job.is_none() {
                let ip = self.disc_ip.clone();
                self.disc_config_job =
                    Some(thread::spawn(move || disc_write_setting(&ip, tag, value)));
            }
        }
    }

    fn start_write(&mut self) {
        self.confirm_write = false;
        let preset = Preset {
            device: "SNOWSKY Melody".to_owned(),
            global_gain: self.global_gain,
            bands: self.bands.clone(),
        };
        let slot = self.user_slot;
        match validate_dac_preset(preset) {
            Ok(preset) => {
                self.status = format!("Đang ghi và kiểm tra lại {}...", user_slot_name(slot));
                self.write_job = Some(thread::spawn(move || write_device(preset, slot)));
            }
            Err(error) => self.status = error,
        }
    }

    fn finish_write_if_ready(&mut self) {
        let is_finished = self.write_job.as_ref().is_some_and(JoinHandle::is_finished);
        if !is_finished {
            return;
        }
        let Some(job) = self.write_job.take() else {
            return;
        };
        match job.join() {
            Ok(Ok(state)) => {
                self.device_info = format!(
                    "Firmware {}  •  {}  •  {} band PEQ  •  đã đọc lại",
                    state.firmware,
                    user_slot_name(state.slot as u8),
                    state.bands.len()
                );
                self.global_gain = state.global_gain.clamp(-12.0, 12.0);
                self.bands = state.bands.into_iter().map(clamp_band).collect();
                self.last_live_bands = self.bands.clone();
                self.last_live_gain = self.global_gain;
                if USER_SLOTS.contains(&(state.slot as u8)) {
                    self.user_slot = state.slot as u8;
                }
                self.status = format!(
                    "Đã ghi và xác minh cấu hình trên {}.",
                    user_slot_name(state.slot as u8)
                );
            }
            Ok(Err(error)) => {
                self.device_info = "Chưa xác minh sau khi ghi".to_owned();
                self.status = format!("Ghi DAC thất bại: {error}");
            }
            Err(_) => {
                self.device_info = "Chưa xác minh sau khi ghi".to_owned();
                self.status = "Tác vụ ghi DAC kết thúc bất thường.".to_owned();
            }
        }
    }

    fn draw_chart(&mut self, ui: &mut egui::Ui) {
        let gain = self.global_gain;
        let mut bands = std::mem::take(&mut self.bands);
        self.draw_chart_bands(ui, &mut bands, gain);
        self.bands = bands;
    }

    fn draw_chart_bands(&mut self, ui: &mut egui::Ui, bands: &mut [Band], global_gain: f64) -> bool {
        let (response, painter) =
            ui.allocate_painter(Vec2::new(ui.available_width(), (ui.available_height() * 0.36).clamp(130.0, 460.0)), egui::Sense::click_and_drag());
        let rect = response.rect;
        painter.rect_filled(rect, 4.0, Color32::from_rgb(24, 24, 28));

        const FREQ_MIN: f64 = 20.0;
        const FREQ_MAX: f64 = 20_000.0;
        const DB_MAX: f64 = 15.0;
        let grid_stroke = Stroke::new(1.0, Color32::from_rgb(45, 45, 52));
        let text_color = Color32::from_rgb(150, 150, 160);

        for freq in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0] {
            let x = map_frequency(rect, freq, FREQ_MIN, FREQ_MAX);
            painter.line_segment(
                [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                grid_stroke,
            );
            let label = if freq >= 1000.0 {
                format!("{}k", (freq / 1000.0) as u32)
            } else {
                format!("{freq:.0}")
            };
            painter.text(
                Pos2::new(x + 2.0, rect.bottom() - 3.0),
                egui::Align2::LEFT_BOTTOM,
                label,
                egui::FontId::proportional(11.0),
                text_color,
            );
        }

        for db in [-12.0, -6.0, 0.0, 6.0, 12.0] {
            let y = map_db(rect, db, DB_MAX);
            let stroke = if db == 0.0 {
                Stroke::new(1.0, Color32::from_rgb(90, 90, 100))
            } else {
                grid_stroke
            };
            painter.line_segment(
                [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                stroke,
            );
            painter.text(
                Pos2::new(rect.left() + 4.0, y - 2.0),
                egui::Align2::LEFT_BOTTOM,
                format!("{db:+.0}"),
                egui::FontId::proportional(11.0),
                text_color,
            );
        }

        if rect.width() < 2.0 || bands.is_empty() {
            return false;
        }
        let sample_count = rect.width().ceil() as usize;
        let points: Vec<Pos2> = (0..sample_count)
            .map(|index| {
                let fraction = index as f64 / (sample_count.saturating_sub(1).max(1) as f64);
                let freq = FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(fraction);
                let db = (global_gain
                    + bands
                        .iter()
                        .map(|band| response_db(band, freq))
                        .sum::<f64>())
                .clamp(-DB_MAX, DB_MAX);
                Pos2::new(
                    rect.left() + fraction as f32 * rect.width(),
                    map_db(rect, db, DB_MAX),
                )
            })
            .collect();
        painter.add(egui::Shape::line(
            points,
            Stroke::new(2.0, self.accent()),
        ));

        let mut changed = false;
        if response.drag_started() {
            if let Some(pos) = response.interact_pointer_pos() {
                self.drag_band = bands
                    .iter()
                    .enumerate()
                    .map(|(index, band)| {
                        let x = map_frequency(rect, band.freq as f64, FREQ_MIN, FREQ_MAX);
                        let y = map_db(
                            rect,
                            (global_gain + band.gain).clamp(-DB_MAX, DB_MAX),
                            DB_MAX,
                        );
                        (index, (pos.x - x).powi(2) + (pos.y - y).powi(2))
                    })
                    .filter(|(_, dist)| *dist < 20.0f32.powi(2))
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(index, _)| index);
            }
        }
        if response.dragged() {
            if let (Some(index), Some(pos)) = (self.drag_band, response.interact_pointer_pos()) {
                if let Some(band) = bands.get_mut(index) {
                    let fraction =
                        ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0) as f64;
                    band.freq =
                        (FREQ_MIN * (FREQ_MAX / FREQ_MIN).powf(fraction)).round() as u32;
                    let db = DB_MAX
                        - ((pos.y - rect.top()) / rect.height()).clamp(0.0, 1.0) as f64
                            * DB_MAX
                            * 2.0;
                    band.gain = ((db - global_gain) * 10.0).round() / 10.0;
                    band.gain = band.gain.clamp(-12.0, 12.0);
                }
            }
        }
        if response.drag_stopped() {
            changed = self.drag_band.is_some();
            self.drag_band = None;
        }
        for band in bands.iter() {
            let x = map_frequency(rect, band.freq as f64, FREQ_MIN, FREQ_MAX);
            let y = map_db(
                rect,
                (global_gain + band.gain).clamp(-DB_MAX, DB_MAX),
                DB_MAX,
            );
            painter.circle_filled(Pos2::new(x, y), 5.0, Color32::WHITE);
            painter.circle_stroke(
                Pos2::new(x, y),
                5.0,
                Stroke::new(1.5, self.accent()),
            );
        }
        changed
    }

    fn save_preset(&mut self) {
        let Some(path) = preset_dialog().save_file() else {
            return;
        };
        let preset = Preset {
            device: "SNOWSKY Melody".to_owned(),
            global_gain: self.global_gain,
            bands: self.bands.clone(),
        };
        match serde_json::to_string_pretty(&preset)
            .map_err(|error| error.to_string())
            .and_then(|json| fs::write(&path, json).map_err(|error| error.to_string()))
        {
            Ok(()) => self.status = format!("Đã lưu preset: {}", path.display()),
            Err(error) => self.status = format!("Không thể lưu preset: {error}"),
        }
    }

    fn load_preset(&mut self) {
        let Some(path) = preset_dialog().pick_file() else {
            return;
        };
        match fs::read_to_string(&path)
            .map_err(|error| error.to_string())
            .and_then(|text| {
                serde_json::from_str::<Preset>(&text).map_err(|error| error.to_string())
            })
            .and_then(validate_preset)
        {
            Ok(preset) => {
                self.global_gain = preset.global_gain;
                self.bands = preset.bands;
                self.status = format!("Đã mở preset (chỉ trên máy): {}", path.display());
            }
            Err(error) => self.status = format!("Không thể mở preset: {error}"),
        }
    }
}

fn preset_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new()
        .add_filter("Preset JSON", &["json"])
        .set_file_name("melody-preset.json")
}

fn read_device() -> Result<DeviceState, String> {
    let api = HidApi::new().map_err(|error| format!("Không khởi tạo được HID: {error}"))?;
    let device_info = api
        .device_list()
        .find(|info| is_melody(info))
        .ok_or_else(|| {
            if disc_present() {
                "Đã nhận diện SNOWSKY DISC (VID_2972 PID_0158). Thiết bị này không có giao diện HID điều khiển như Melody nên chưa đọc/ghi PEQ được.".to_owned()
            } else {
                "Không thấy SNOWSKY Melody. Kiểm tra cáp USB rồi thử lại.".to_owned()
            }
        })?;
    let device = api
        .open_path(device_info.path())
        .map_err(|error| format!("Không mở được SNOWSKY Melody: {error}"))?;
    let mut sequence = 0u16;

    read_device_state(&device, &mut sequence)
}

fn read_device_state(device: &HidDevice, sequence: &mut u16) -> Result<DeviceState, String> {
    let firmware = read_command(device, 0x0B, &[], sequence)?
        .get(..3)
        .ok_or_else(|| "DAC không trả lời lệnh đọc firmware.".to_owned())?
        .iter()
        .map(u8::to_string)
        .collect::<Vec<_>>()
        .join(".");

    let slot_payload = read_command(device, 0x16, &[], sequence)
        .map_err(|error| format!("Không đọc được slot hiện tại: {error}"))?;
    let slot = slot_payload
        .first()
        .copied()
        .map(i32::from)
        .ok_or_else(|| "DAC trả về dữ liệu slot không hợp lệ.".to_owned())?;
    let gain_payload = read_command(device, 0x17, &[], sequence)
        .map_err(|error| format!("Không đọc được global gain: {error}"))?;
    let global_gain = gain_payload
        .get(..2)
        .map(|bytes| i16::from_be_bytes([bytes[0], bytes[1]]) as f64 / 10.0)
        .ok_or_else(|| "DAC trả về dữ liệu global gain không hợp lệ.".to_owned())?;

    let mut bands = Vec::with_capacity(10);
    for index in 0..10 {
        let payload = read_command(device, 0x15, &[index as u8], sequence)
            .map_err(|_| format!("Đọc band {} thất bại.", index + 1))?;
        if payload.len() < 8 {
            return Err(format!("Đọc band {} thất bại.", index + 1));
        }
        bands.push(Band {
            index: payload[0] as usize,
            gain: i16::from_be_bytes([payload[1], payload[2]]) as f64 / 10.0,
            freq: u16::from_be_bytes([payload[3], payload[4]]) as u32,
            q: u16::from_be_bytes([payload[5], payload[6]]) as f64 / 100.0,
            filter_type: payload[7] as usize,
        });
    }

    Ok(DeviceState {
        firmware,
        slot,
        global_gain,
        bands,
    })
}

fn write_live_bands(bands: Vec<Band>, gain: Option<f64>, slot: u8) -> Result<(), String> {
    let api = HidApi::new().map_err(|error| format!("Không khởi tạo được HID: {error}"))?;
    let device_info = api
        .device_list()
        .find(|info| is_melody(info))
        .ok_or_else(|| "Không thấy SNOWSKY Melody.".to_owned())?;
    let device = api
        .open_path(device_info.path())
        .map_err(|error| format!("Không mở được SNOWSKY Melody: {error}"))?;
    let mut sequence = 0u16;
    for band in &bands {
        let payload = encode_band(band)?;
        write_command(&device, 0x15, &payload, &mut sequence)?;
    }
    if let Some(gain) = gain {
        let payload = encode_melody_global_gain(gain)?;
        write_command(&device, 0x17, &payload, &mut sequence)?;
    }
    write_command(&device, 0x19, &[slot], &mut sequence)?;
    Ok(())
}

fn encode_balance(balance: i16) -> Vec<u8> {
    vec![
        balance.max(0) as u8,
        (-balance).max(0) as u8,
    ]
}

fn disc_present() -> bool {
    std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "if (Get-PnpDevice -PresentOnly -ErrorAction SilentlyContinue | Where-Object { $_.InstanceId -match 'VID_2972&PID_0158' }) { 'yes' }",
        ])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).contains("yes"))
        .unwrap_or(false)
}

fn open_melody() -> Result<HidDevice, String> {
    let api = HidApi::new().map_err(|error| format!("Không khởi tạo được HID: {error}"))?;
    let device_info = api
        .device_list()
        .find(|info| is_melody(info))
        .ok_or_else(|| "Không thấy SNOWSKY Melody. Kiểm tra cáp USB rồi thử lại.".to_owned())?;
    api.open_path(device_info.path())
        .map_err(|error| format!("Không mở được SNOWSKY Melody: {error}"))
}

fn read_config() -> Result<DacConfig, String> {
    let device = open_melody()?;
    let mut sequence = 0u16;
    let balance_payload = read_command(&device, 0x07, &[], &mut sequence)?;
    let balance = if balance_payload.len() >= 2 {
        balance_payload[0] as i16 - balance_payload[1] as i16
    } else {
        0
    };
    let mut read = |cmd: u8| -> Result<u8, String> {
        read_command(&device, cmd, &[], &mut sequence)?
            .first()
            .copied()
            .ok_or_else(|| format!("DAC không trả lời lệnh {cmd:02X}."))
    };
    Ok(DacConfig {
        volume_max: read(0x01)?,
        volume: read(0x02)?,
        dac_filter: read(0x04)?,
        gain_high: read(0x05)? != 0,
        coaxial: read(0x08)? != 0,
        uac: read(0x09)?,
        hid_mode: read(0x0C)?,
        dre: read(0x20)? != 0,
        class_h: read(0x32)? != 0,
        balance,
        led: read(0x06)? != 0,
        mic: read(0x12)? != 0,
    })
}

fn write_config(cmd: u8, value: Vec<u8>) -> Result<DacConfig, String> {
    let device = open_melody()?;
    let mut sequence = 0u16;
    write_command(&device, cmd, &value, &mut sequence)?;
    thread::sleep(Duration::from_millis(50));
    drop(device);
    read_config()
}

fn select_and_read_device(slot: u8) -> Result<DeviceState, String> {
    if !USER_SLOTS.contains(&slot) {
        return Err(format!("USER slot không hợp lệ: {slot}."));
    }
    let api = HidApi::new().map_err(|error| format!("Không khởi tạo được HID: {error}"))?;
    let device_info = api
        .device_list()
        .find(|info| is_melody(info))
        .ok_or_else(|| "Không thấy SNOWSKY Melody. Kiểm tra cáp USB rồi thử lại.".to_owned())?;
    let device = api
        .open_path(device_info.path())
        .map_err(|error| format!("Không mở được SNOWSKY Melody: {error}"))?;
    let mut sequence = 0u16;
    write_command(&device, 0x16, &[slot], &mut sequence)
        .map_err(|error| format!("Không chọn được {}: {error}", user_slot_name(slot)))?;
    thread::sleep(Duration::from_millis(400));
    let state = read_device_state(&device, &mut sequence)?;
    if state.slot != i32::from(slot) {
        return Err(format!(
            "DAC báo slot {} sau khi chọn {}.",
            state.slot,
            user_slot_name(slot)
        ));
    }
    Ok(state)
}

fn write_device(preset: Preset, slot: u8) -> Result<DeviceState, String> {
    let preset = validate_dac_preset(preset)?;
    if !USER_SLOTS.contains(&slot) {
        return Err(format!("USER slot không hợp lệ: {slot}."));
    }

    let api = HidApi::new().map_err(|error| format!("Không khởi tạo được HID: {error}"))?;
    let device_info = api
        .device_list()
        .find(|info| is_melody(info))
        .ok_or_else(|| "Không thấy SNOWSKY Melody. Kiểm tra cáp USB rồi thử lại.".to_owned())?;
    let device = api
        .open_path(device_info.path())
        .map_err(|error| format!("Không mở được SNOWSKY Melody: {error}"))?;
    let mut sequence = 0u16;

    write_command(&device, 0x16, &[slot], &mut sequence)
        .map_err(|error| format!("Không chọn được {}: {error}", user_slot_name(slot)))?;
    let selected_slot = read_command(&device, 0x16, &[], &mut sequence)
        .map_err(|error| format!("Không xác minh được USER slot: {error}"))?;
    if selected_slot.as_slice() != [slot] {
        return Err(format!(
            "DAC báo slot {:?} sau khi chọn {}.",
            selected_slot,
            user_slot_name(slot)
        ));
    }

    for band in &preset.bands {
        let payload = encode_band(band)?;
        write_command(&device, 0x15, &payload, &mut sequence).map_err(|error| {
            format!(
                "Lỗi khi ghi band {}. Slot có thể đã nhận một phần cấu hình; \
                 hãy đọc lại DAC trước khi thử tiếp. {error}",
                band.index + 1
            )
        })?;
    }

    let gain_payload = encode_melody_global_gain(preset.global_gain)?;
    write_command(&device, 0x17, &gain_payload, &mut sequence).map_err(|error| {
        format!(
            "Không ghi được global gain. Slot có thể đã nhận một phần cấu hình; \
             hãy đọc lại DAC trước khi thử tiếp. {error}"
        )
    })?;
    write_command(&device, 0x19, &[slot], &mut sequence).map_err(|error| {
        format!(
            "Không gửi được lệnh lưu. Cấu hình trong DAC có thể chưa được lưu bền vững. {error}"
        )
    })?;

    let actual = read_device_state(&device, &mut sequence)
        .map_err(|error| format!("Đã gửi lệnh lưu nhưng đọc xác minh thất bại: {error}"))?;
    verify_written_preset(&preset, slot, &actual)?;
    Ok(actual)
}

fn read_command(
    device: &HidDevice,
    command: u8,
    payload: &[u8],
    sequence: &mut u16,
) -> Result<Vec<u8>, String> {
    let current_sequence = *sequence;
    *sequence = sequence.wrapping_add(1);
    let frame = command_frame(command, payload, current_sequence)?;
    let mut report = vec![0; REPORT_LENGTH];
    report[0] = REPORT_ID;
    report[1..1 + frame.len()].copy_from_slice(&frame);
    device
        .write(&report)
        .map_err(|error| format!("Gửi lệnh đọc thất bại: {error}"))?;

    // Drain stale replies (e.g. write acks) until the matching command answers.
    for _ in 0..20 {
        let mut response = [0; REPORT_LENGTH];
        let count = device
            .read_timeout(&mut response, 1500)
            .map_err(|error| format!("Đọc phản hồi DAC thất bại: {error}"))?;
        if count == 0 {
            break;
        }
        if std::env::args().any(|a| a.starts_with("--probe")) {
            println!(
                "cmd={command:02X} count={count} raw={:02X?}",
                &response[..count.min(24)]
            );
        }
        if count >= 6 && response[5] == command {
            thread::sleep(Duration::from_millis(25));
            return parse_response(&response[..count], command);
        }
    }
    thread::sleep(Duration::from_millis(25));
    Err("Phản hồi DAC không hợp lệ hoặc hết thời gian chờ.".to_owned())
}

fn write_command(
    device: &HidDevice,
    command: u8,
    payload: &[u8],
    sequence: &mut u16,
) -> Result<(), String> {
    let current_sequence = *sequence;
    *sequence = sequence.wrapping_add(1);
    let frame = command_frame_with_header([0xAA, 0x0A], command, payload, current_sequence)?;
    let mut report = vec![0; REPORT_LENGTH];
    report[0] = REPORT_ID;
    report[1..1 + frame.len()].copy_from_slice(&frame);
    device
        .write(&report)
        .map_err(|error| format!("Gửi lệnh ghi {command:02X} thất bại: {error}"))?;
    thread::sleep(Duration::from_millis(25));
    Ok(())
}

fn command_frame(command: u8, payload: &[u8], sequence: u16) -> Result<Vec<u8>, String> {
    command_frame_with_header([0xBB, 0x0B], command, payload, sequence)
}

fn command_frame_with_header(
    header: [u8; 2],
    command: u8,
    payload: &[u8],
    sequence: u16,
) -> Result<Vec<u8>, String> {
    if payload.len() > u8::MAX as usize || payload.len() + 8 > REPORT_LENGTH - 1 {
        return Err("Payload lệnh HID quá dài.".to_owned());
    }
    let mut frame = vec![0; 8 + payload.len()];
    frame[..2].copy_from_slice(&header);
    frame[2..4].copy_from_slice(&sequence.to_be_bytes());
    frame[4] = command;
    frame[5] = payload.len() as u8;
    frame[6..6 + payload.len()].copy_from_slice(payload);
    frame[6 + payload.len()] = crc8(&frame[..6 + payload.len()]);
    frame[7 + payload.len()] = 0xEE;
    Ok(frame)
}

fn parse_response(response: &[u8], command: u8) -> Result<Vec<u8>, String> {
    if response.len() < 8
        || response[0] != REPORT_ID
        || response[1] != 0xBB
        || response[2] != 0x0B
        || response[5] != command
    {
        return Err("Phản hồi DAC không hợp lệ hoặc hết thời gian chờ.".to_owned());
    }
    let payload_len = response[6] as usize;
    let payload_end = 7 + payload_len;
    // Do not validate the tail: normal replies end CRC+0xEE, but the firmware
    // reply has neither and carries stale bytes after the payload (seen on hardware).
    if payload_end > response.len() {
        return Err("Phản hồi DAC bị thiếu dữ liệu.".to_owned());
    }
    Ok(response[7..payload_end].to_vec())
}

fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0, |mut crc, byte| {
        crc ^= byte;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0x8C
            } else {
                crc >> 1
            };
        }
        crc
    })
}

fn user_slot_name(slot: u8) -> &'static str {
    match slot {
        160 => "USER1",
        161 => "USER2",
        162 => "USER3",
        _ => "USER slot",
    }
}

fn validate_dac_preset(preset: Preset) -> Result<Preset, String> {
    let preset = validate_preset(preset)?;
    for band in &preset.bands {
        if !matches!(band.filter_type, 0 | 1 | 2 | 4 | 5) {
            return Err(format!(
                "Band {} dùng filter {} chưa được xác nhận cho Melody. \
                 Chọn Peak, Low Shelf, High Shelf, Low Pass hoặc High Pass.",
                band.index + 1,
                TYPE_NAMES[band.filter_type]
            ));
        }
    }
    Ok(preset)
}

fn encode_band(band: &Band) -> Result<Vec<u8>, String> {
    if band.index >= 10
        || !matches!(band.filter_type, 0 | 1 | 2 | 4 | 5)
        || !(20..=20_000).contains(&band.freq)
        || !band.gain.is_finite()
        || !(-12.0..=12.0).contains(&band.gain)
        || !band.q.is_finite()
        || !(0.1..=10.0).contains(&band.q)
    {
        return Err(format!("Thông số band {} không hợp lệ.", band.index + 1));
    }

    let gain = (band.gain * 10.0).round() as i16;
    let frequency = band.freq as u16;
    let q = (band.q * 100.0).round() as u16;
    let [gain_hi, gain_lo] = gain.to_be_bytes();
    let [freq_hi, freq_lo] = frequency.to_be_bytes();
    let [q_hi, q_lo] = q.to_be_bytes();
    Ok(vec![
        band.index as u8,
        gain_hi,
        gain_lo,
        freq_hi,
        freq_lo,
        q_hi,
        q_lo,
        band.filter_type as u8,
    ])
}

fn encode_melody_global_gain(gain_db: f64) -> Result<[u8; 2], String> {
    if !gain_db.is_finite() || !(-12.0..=12.0).contains(&gain_db) {
        return Err("Global gain phải nằm trong khoảng -12 đến +12 dB.".to_owned());
    }
    let whole_db = gain_db.trunc();
    Ok(((whole_db * 10.0) as i16).to_be_bytes())
}

fn verify_written_preset(expected: &Preset, slot: u8, actual: &DeviceState) -> Result<(), String> {
    if actual.slot != i32::from(slot) {
        return Err(format!(
            "Xác minh slot thất bại: cần {}, DAC báo {}.",
            user_slot_name(slot),
            actual.slot
        ));
    }
    let expected_gain = expected.global_gain.trunc();
    if (actual.global_gain - expected_gain).abs() > 0.051 {
        return Err(format!(
            "Xác minh global gain thất bại: cần {expected_gain:.1} dB, DAC báo {:.1} dB.",
            actual.global_gain
        ));
    }
    for expected_band in &expected.bands {
        let actual_band = actual
            .bands
            .iter()
            .find(|band| band.index == expected_band.index)
            .ok_or_else(|| format!("DAC không trả về band {}.", expected_band.index + 1))?;
        let expected_gain = (expected_band.gain * 10.0).round() / 10.0;
        let expected_q = (expected_band.q * 100.0).round() / 100.0;
        if actual_band.freq != expected_band.freq
            || (actual_band.gain - expected_gain).abs() > 0.051
            || (actual_band.q - expected_q).abs() > 0.0051
            || actual_band.filter_type != expected_band.filter_type
        {
            return Err(format!(
                "Xác minh band {} thất bại (tần số {} Hz, gain {:.1} dB, Q {:.2}, filter {}). \
                 Đọc được {} Hz, {:.1} dB, Q {:.2}, filter {}.",
                expected_band.index + 1,
                expected_band.freq,
                expected_gain,
                expected_q,
                TYPE_NAMES[expected_band.filter_type],
                actual_band.freq,
                actual_band.gain,
                actual_band.q,
                TYPE_NAMES[actual_band.filter_type.min(TYPE_NAMES.len() - 1)]
            ));
        }
    }
    Ok(())
}

fn validate_preset(preset: Preset) -> Result<Preset, String> {
    if !preset.global_gain.is_finite() || !(-12.0..=12.0).contains(&preset.global_gain) {
        return Err("Global gain phải nằm trong khoảng -12 đến +12 dB.".to_owned());
    }
    if preset.bands.len() != 10 {
        return Err("Preset phải có đủ 10 band.".to_owned());
    }
    let mut seen = [false; 10];
    for band in &preset.bands {
        if band.index >= seen.len()
            || seen[band.index]
            || band.filter_type >= TYPE_NAMES.len()
            || !(20..=20_000).contains(&band.freq)
            || !band.gain.is_finite()
            || !(-12.0..=12.0).contains(&band.gain)
            || !band.q.is_finite()
            || !(0.1..=10.0).contains(&band.q)
        {
            return Err(format!(
                "Thông số band {} không hợp lệ.",
                band.index.saturating_add(1)
            ));
        }
        seen[band.index] = true;
    }
    let mut bands = preset.bands;
    bands.sort_by_key(|band| band.index);
    Ok(Preset { bands, ..preset })
}

fn clamp_band(mut band: Band) -> Band {
    band.index = band.index.min(9);
    band.filter_type = band.filter_type.min(TYPE_NAMES.len() - 1);
    band.freq = band.freq.clamp(20, 20_000);
    band.gain = band.gain.clamp(-12.0, 12.0);
    band.q = band.q.clamp(0.1, 10.0);
    band
}

fn map_frequency(rect: Rect, frequency: f64, min: f64, max: f64) -> f32 {
    let fraction = (frequency.clamp(min, max) / min).ln() / (max / min).ln();
    rect.left() + fraction as f32 * rect.width()
}

fn map_db(rect: Rect, db: f64, max: f64) -> f32 {
    rect.center().y - db as f32 / max as f32 * (rect.height() / 2.0 - 8.0)
}

fn response_db(band: &Band, frequency: f64) -> f64 {
    let sample_rate = 48_000.0;
    let amplitude = 10.0_f64.powf(band.gain / 40.0);
    let omega_0 = 2.0 * std::f64::consts::PI * band.freq as f64 / sample_rate;
    let alpha = omega_0.sin() / (2.0 * band.q.max(0.05));
    let cosine = omega_0.cos();
    let (b0, b1, b2, a0, a1, a2) = match band.filter_type {
        1 => {
            let s = 2.0 * amplitude.sqrt() * alpha;
            (
                amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cosine + s),
                2.0 * amplitude * ((amplitude - 1.0) - (amplitude + 1.0) * cosine),
                amplitude * ((amplitude + 1.0) - (amplitude - 1.0) * cosine - s),
                (amplitude + 1.0) + (amplitude - 1.0) * cosine + s,
                -2.0 * ((amplitude - 1.0) + (amplitude + 1.0) * cosine),
                (amplitude + 1.0) + (amplitude - 1.0) * cosine - s,
            )
        }
        2 => {
            let s = 2.0 * amplitude.sqrt() * alpha;
            (
                amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cosine + s),
                -2.0 * amplitude * ((amplitude - 1.0) + (amplitude + 1.0) * cosine),
                amplitude * ((amplitude + 1.0) + (amplitude - 1.0) * cosine - s),
                (amplitude + 1.0) - (amplitude - 1.0) * cosine + s,
                2.0 * ((amplitude - 1.0) - (amplitude + 1.0) * cosine),
                (amplitude + 1.0) - (amplitude - 1.0) * cosine - s,
            )
        }
        _ => (
            1.0 + alpha * amplitude,
            -2.0 * cosine,
            1.0 - alpha * amplitude,
            1.0 + alpha / amplitude,
            -2.0 * cosine,
            1.0 - alpha / amplitude,
        ),
    };

    let omega = 2.0 * std::f64::consts::PI * frequency / sample_rate;
    let numerator_real = b0 + b1 * omega.cos() + b2 * (2.0 * omega).cos();
    let numerator_imaginary = -(b1 * omega.sin() + b2 * (2.0 * omega).sin());
    let denominator_real = a0 + a1 * omega.cos() + a2 * (2.0 * omega).cos();
    let denominator_imaginary = -(a1 * omega.sin() + a2 * (2.0 * omega).sin());
    let magnitude = ((numerator_real.powi(2) + numerator_imaginary.powi(2))
        / (denominator_real.powi(2) + denominator_imaginary.powi(2)).max(1e-12))
    .sqrt();
    20.0 * magnitude.max(1e-9).log10()
}

fn probe_cli() {
    match HidApi::new() {
        Ok(api) => {
            let mut found = 0;
            for info in api.device_list() {
                if info.vendor_id() == DEVICE_VID {
                    found += 1;
                    println!(
                        "HID vid={:04X} pid={:04X} usage_page={:04X} usage={:04X} interface={} product={:?} path={:?}",
                        info.vendor_id(),
                        info.product_id(),
                        info.usage_page(),
                        info.usage(),
                        info.interface_number(),
                        info.product_string(),
                        info.path()
                    );
                }
            }
            println!("vendor devices: {found}");
        }
        Err(e) => println!("HidApi error: {e}"),
    }
    match read_device() {
        Ok(st) => println!(
            "READ OK firmware={} slot={} gain={} bands={}",
            st.firmware,
            st.slot,
            st.global_gain,
            st.bands.len()
        ),
        Err(e) => println!("READ ERR {e}"),
    }
}

/// egui's bundled font has no Vietnamese glyphs; load Segoe UI from Windows
/// so Vietnamese (and English) text renders correctly.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, path) in [
        ("segoe-ui", "C:\\Windows\\Fonts\\segoeui.ttf"),
        ("segoe-ui-bold", "C:\\Windows\\Fonts\\segoeuib.ttf"),
    ] {
        if let Ok(bytes) = fs::read(path) {
            fonts.font_data.insert(
                name.to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().insert(0, name.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);
}

fn probe_slots_cli() {
    let api = match HidApi::new() { Ok(a) => a, Err(e) => { println!("HidApi error: {e}"); return; } };
    let Some(info) = api.device_list().find(|i| is_melody(i)) else {
        println!("Melody not found"); return;
    };
    let device = match api.open_path(info.path()) { Ok(d) => d, Err(e) => { println!("open error: {e}"); return; } };
    let mut seq = 0u16;
    let original = match read_device_state(&device, &mut seq) {
        Ok(st) => { println!("ORIGINAL slot={} gain={} band1={}Hz/{}dB band10={}Hz/{}dB", st.slot, st.global_gain, st.bands[0].freq, st.bands[0].gain, st.bands[9].freq, st.bands[9].gain); st }
        Err(e) => { println!("ORIGINAL READ ERR {e}"); return; }
    };
    for slot in USER_SLOTS {
        match write_command(&device, 0x16, &[slot], &mut seq) {
            Ok(()) => {}
            Err(e) => { println!("SELECT {slot} ERR {e}"); break; }
        }
        thread::sleep(Duration::from_millis(400));
        match read_device_state(&device, &mut seq) {
            Ok(st) => {
                let bands: Vec<String> = st.bands.iter().map(|b| format!("{}Hz/{:+.1}dB/Q{:.2}/t{}", b.freq, b.gain, b.q, b.filter_type)).collect();
                println!("SLOT select={slot} reported={} gain={} bands=[{}]", st.slot, st.global_gain, bands.join(", "));
            }
            Err(e) => println!("SLOT select={slot} READ ERR {e}"),
        }
    }
    // Restore the original active slot.
    let orig = original.slot as u8;
    match write_command(&device, 0x16, &[orig], &mut seq) {
        Ok(()) => {
            thread::sleep(Duration::from_millis(400));
            match read_device_state(&device, &mut seq) {
                Ok(st) => println!("RESTORED slot={} gain={} band1={}Hz/{}dB band10={}Hz/{}dB", st.slot, st.global_gain, st.bands[0].freq, st.bands[0].gain, st.bands[9].freq, st.bands[9].gain),
                Err(e) => println!("RESTORE READ ERR {e}"),
            }
        }
        Err(e) => println!("RESTORE SELECT {orig} ERR {e}"),
    }
}

fn disc_read(host: &str) -> Result<(String, Vec<Band>, f64), String> {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect((host, 12100))
        .map_err(|error| format!("Không kết nối được DISC tại {host}:12100 ({error}). Kiểm tra DISC đã vào cùng mạng LAN và đóng app FiiO trên điện thoại (DISC chỉ nhận một kết nối)."))?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
    let mut pending = String::new();
    let mut query = |stream: &mut std::net::TcpStream,
                     pending: &mut String,
                     tag: &str,
                     reply_tag: &str|
     -> Result<String, String> {
        stream
            .write_all(format!("{tag}0008").as_bytes())
            .map_err(|error| error.to_string())?;
        for _ in 0..10 {
            if let Some(pos) = pending.find(reply_tag) {
                let frame = pending[pos..].to_owned();
                *pending = String::new();
                return Ok(frame);
            }
            let mut buffer = vec![0u8; 65536];
            let count = stream.read(&mut buffer).map_err(|error| {
                format!("DISC không trả lời ({error}). Đóng app FiiO trên điện thoại rồi thử lại.")
            })?;
            if count == 0 {
                break;
            }
            pending.push_str(&String::from_utf8_lossy(&buffer[..count]));
        }
        Err("DISC không trả lời đúng dữ liệu. Đóng app FiiO trên điện thoại rồi thử lại.".to_owned())
    };
    let settings = query(&mut stream, &mut pending, "0501", "a501")?;
    let volume = settings
        .split("\"currentVolume\":")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .unwrap_or("?");
    let soc = settings
        .split("\"soc_version\":")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .unwrap_or("?");
    let master_frame = query(&mut stream, &mut pending, "0629", "a629")?;
    let master = master_frame
        .split("a629")
        .nth(1)
        .and_then(|rest| rest.get(4..8))
        .and_then(|hex| i16::from_str_radix(hex, 16).ok())
        .map(|value| value as f64 / 10.0)
        .unwrap_or(0.0);
    let peq = query(&mut stream, &mut pending, "0628", "a628")?;
    let mut bands: Vec<Band> = Vec::new();
    if let Some(hex) = peq.split("a628").nth(1) {
        let payload = &hex[8.min(hex.len())..];
        let clean: String = payload.chars().filter(|c| c.is_ascii_hexdigit()).collect();
        let raw: Vec<u8> = (0..clean.len() / 2)
            .filter_map(|i| u8::from_str_radix(&clean[i * 2..i * 2 + 2], 16).ok())
            .collect();
        if raw.len() >= 2 {
            for index in 0..10 {
                let offset = 2 + index * 7;
                if offset + 7 > raw.len() {
                    break;
                }
                bands.push(Band {
                    index,
                    filter_type: raw[offset + 6] as usize,
                    freq: u16::from_be_bytes([raw[offset + 2], raw[offset + 3]]) as u32,
                    gain: i16::from_be_bytes([raw[offset], raw[offset + 1]]) as f64 / 10.0,
                    q: u16::from_be_bytes([raw[offset + 4], raw[offset + 5]]) as f64 / 100.0,
                });
            }
        }
    }
    if bands.is_empty() {
        return Err("Đọc được DISC nhưng chưa giải mã được PEQ.".to_owned());
    }
    Ok((
        format!("SNOWSKY DISC @ {host}  •  Firmware SOC: {soc}  •  Volume: {volume} / 120"),
        bands,
        master,
    ))
}

fn disc_connect(host: &str) -> Result<std::net::TcpStream, String> {
    let stream = std::net::TcpStream::connect((host, 12100))
        .map_err(|error| format!("Không kết nối được DISC tại {host}:12100 ({error})."))?;
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
    Ok(stream)
}

fn disc_write_master(host: &str, master: f64) -> Result<(), String> {
    use std::io::Write;
    let mut stream = disc_connect(host)?;
    let value = (master * 10.0).round() as i16 as u16;
    let payload = format!("{value:04X}");
    stream
        .write_all(format!("0630{:04X}{payload}", 8 + payload.len()).as_bytes())
        .map_err(|error| error.to_string())
}

fn disc_write_eq(host: &str, eq: u16) -> Result<(), String> {
    use std::io::Write;
    let mut stream = disc_connect(host)?;
    let payload = format!("{eq:04X}");
    stream
        .write_all(format!("0690{:04X}{payload}", 8 + payload.len()).as_bytes())
        .map_err(|error| error.to_string())
}

fn disc_write_peq(host: &str, bands: &[Band]) -> Result<(), String> {
    use std::io::Write;
    let mut stream = disc_connect(host)?;
    let items: Vec<String> = bands
        .iter()
        .map(|band| {
            format!(
                "{{\"position\":{},\"frequency\":{},\"filterType\":{},\"gain\":\"{:.1}\",\"qValue\":\"{:.2}\"}}",
                band.index, band.freq, band.filter_type, band.gain, band.q
            )
        })
        .collect();
    let payload = format!("{:04X}[{}]", bands.len(), items.join(","));
    stream
        .write_all(format!("0678{:04X}{payload}", 8 + payload.len()).as_bytes())
        .map_err(|error| error.to_string())
}

fn disc_query_value(
    stream: &mut std::net::TcpStream,
    pending: &mut String,
    tag: &str,
) -> Result<u16, String> {
    use std::io::{Read, Write};
    let reply_tag = format!("a{}", &tag[1..]);
    stream
        .write_all(format!("{tag}0008").as_bytes())
        .map_err(|error| error.to_string())?;
    for _ in 0..10 {
        if let Some(pos) = pending.find(&reply_tag) {
            let rest = &pending[pos + 4..];
            if rest.len() >= 8 {
                let value = u16::from_str_radix(&rest[4..8], 16).unwrap_or(0);
                *pending = rest[8..].to_owned();
                return Ok(value);
            }
        }
        let mut buffer = vec![0u8; 65536];
        let count = stream.read(&mut buffer).map_err(|error| error.to_string())?;
        if count == 0 {
            break;
        }
        pending.push_str(&String::from_utf8_lossy(&buffer[..count]));
    }
    Err(format!("DISC không trả lời lệnh {tag}."))
}

fn disc_read_config(host: &str) -> Result<DiscConfig, String> {
    use std::io::{Read, Write};
    let mut stream = disc_connect(host)?;
    let mut pending = String::new();
    stream
        .write_all(b"05010008")
        .map_err(|error| error.to_string())?;
    let mut buffer = vec![0u8; 65536];
    let count = stream.read(&mut buffer).map_err(|error| error.to_string())?;
    let settings = String::from_utf8_lossy(&buffer[..count]).into_owned();
    let volume = settings
        .split("\"currentVolume\":")
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let gain = disc_query_value(&mut stream, &mut pending, "064a")?;
    let filter_raw = disc_query_value(&mut stream, &mut pending, "0603")?;
    let balance_raw = disc_query_value(&mut stream, &mut pending, "0712")?;
    let dre = disc_query_value(&mut stream, &mut pending, "0813")?;
    let spdif = disc_query_value(&mut stream, &mut pending, "0824")?;
    let work_mode = disc_query_value(&mut stream, &mut pending, "0607")?;
    Ok(DiscConfig {
        volume,
        gain_high: gain != 0,
        filter: if (9..=14).contains(&filter_raw) {
            filter_raw - 9
        } else {
            filter_raw
        },
        balance: {
            let direction = balance_raw >> 8;
            let steps = (balance_raw & 0xff) as i16;
            if direction == 1 { steps } else { -steps }
        },
        dre: dre != 0,
        spdif: spdif != 0,
        work_mode,
    })
}

fn disc_write_setting(host: &str, tag: &str, value: u16) -> Result<DiscConfig, String> {
    use std::io::Write;
    let mut stream = disc_connect(host)?;
    let payload = format!("{value:04X}");
    stream
        .write_all(format!("{tag}{:04X}{payload}", 8 + payload.len()).as_bytes())
        .map_err(|error| error.to_string())?;
    drop(stream);
    thread::sleep(Duration::from_millis(300));
    disc_read_config(host)
}

fn disc_probe(host: &str) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect((host, 12100)).expect("connect DISC");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .ok();
    for tag in ["0501", "0639", "0629", "0628", "064a", "0603", "0712", "0813", "0824", "0607"] {
        let frame = format!("{tag}0008");
        if stream.write_all(frame.as_bytes()).is_err() {
            println!("{tag} write failed");
            break;
        }
        let mut buf = vec![0u8; 65536];
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => println!("{tag} -> {}", String::from_utf8_lossy(&buf[..n])),
            _ => println!("{tag} -> no reply"),
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn settings_path() -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|dir| dir.join("fiio-support-settings.txt")))
        .unwrap_or_else(|| std::path::PathBuf::from("fiio-support-settings.txt"))
}

fn load_settings(app: &mut MelodyControlApp) {
    if let Ok(text) = fs::read_to_string(settings_path()) {
        for line in text.lines() {
            if let Some(value) = line.strip_prefix("accent=") {
                app.accent_index = value.parse().unwrap_or(0);
            }
            if line == "lang=en" {
                app.lang = Lang::En;
            }
        }
    }
}

fn save_settings(app: &MelodyControlApp) {
    let lang = if app.lang == Lang::En { "en" } else { "vi" };
    let _ = fs::write(
        settings_path(),
        format!("accent={}\nlang={lang}\n", app.accent_index),
    );
}

fn main() -> eframe::Result<()> {
    if let Some(arg) = std::env::args().find(|a| a.starts_with("--disc-probe=")) {
        disc_probe(arg.trim_start_matches("--disc-probe="));
        return Ok(());
    }
    if let Some(arg) = std::env::args().find(|a| a.starts_with("--write-cmd=")) {
        let spec = arg.trim_start_matches("--write-cmd=");
        let mut parts = spec.split(':');
        let cmd = u8::from_str_radix(parts.next().unwrap_or("0"), 16).expect("cmd");
        let payload: Vec<u8> = parts
            .next()
            .unwrap_or("")
            .split(',')
            .filter(|p| !p.is_empty())
            .map(|p| u8::from_str_radix(p, 16).expect("byte"))
            .collect();
        let device = open_melody().expect("melody");
        let mut seq = 0u16;
        println!("before {:?}", read_command(&device, cmd, &[], &mut seq));
        write_command(&device, cmd, &payload, &mut seq).expect("write");
        thread::sleep(Duration::from_millis(300));
        println!("after {:?}", read_command(&device, cmd, &[], &mut seq));
        return Ok(());
    }
    if std::env::args().any(|a| a == "--probe-config") {
        let api = HidApi::new().expect("hid");
        let info = api.device_list().find(|i| is_melody(i)).expect("melody");
        let device = api.open_path(info.path()).expect("open");
        let mut seq = 0u16;
        for cmd in 0x00u8..=0x3F {
            match read_command(&device, cmd, &[], &mut seq) {
                Ok(payload) => println!("CMD {cmd:02X} payload={payload:02X?}"),
                Err(_) => println!("CMD {cmd:02X} no-reply"),
            }
        }
        return Ok(());
    }
    if let Some(arg) = std::env::args().find(|a| a.starts_with("--apply-slot=")) {
        if let Ok(slot) = arg.trim_start_matches("--apply-slot=").parse::<u8>() {
            let api = HidApi::new().expect("hid");
            let info = api.device_list().find(|i| is_melody(i)).expect("melody");
            let device = api.open_path(info.path()).expect("open");
            let mut seq = 0u16;
            write_command(&device, 0x19, &[slot], &mut seq).expect("apply");
            thread::sleep(Duration::from_millis(400));
            match read_device_state(&device, &mut seq) {
                Ok(st) => println!("APPLIED slot={} gain={} band1={}Hz/{:.1}dB band2={}Hz/{:.1}dB", st.slot, st.global_gain, st.bands[0].freq, st.bands[0].gain, st.bands[1].freq, st.bands[1].gain),
                Err(e) => println!("APPLY READ ERR {e}"),
            }
        }
        return Ok(());
    }
    if std::env::args().any(|a| a == "--probe-live-band") {
        let api = HidApi::new().expect("hid");
        let info = api.device_list().find(|i| is_melody(i)).expect("melody");
        let device = api.open_path(info.path()).expect("open");
        let mut seq = 0u16;
        let before = read_device_state(&device, &mut seq).expect("read before");
        let orig = before.bands[9].clone();
        println!("BEFORE slot={} band10={}Hz/{:.1}dB/Q{:.2}/t{}", before.slot, orig.freq, orig.gain, orig.q, orig.filter_type);
        let mut changed = orig.clone();
        changed.gain = ((orig.gain + 0.1) * 10.0).round() / 10.0;
        write_command(&device, 0x15, &encode_band(&changed).expect("encode"), &mut seq).expect("write changed");
        thread::sleep(Duration::from_millis(300));
        let mid = read_device_state(&device, &mut seq).expect("read mid");
        println!("CHANGED band10={}Hz/{:.1}dB", mid.bands[9].freq, mid.bands[9].gain);
        write_command(&device, 0x15, &encode_band(&orig).expect("encode"), &mut seq).expect("write restore");
        thread::sleep(Duration::from_millis(300));
        let after = read_device_state(&device, &mut seq).expect("read after");
        println!("RESTORED band10={}Hz/{:.1}dB", after.bands[9].freq, after.bands[9].gain);
        return Ok(());
    }
    if let Some(arg) = std::env::args().find(|a| a.starts_with("--select-slot=")) {
        if let Ok(slot) = arg.trim_start_matches("--select-slot=").parse::<u8>() {
            let api = HidApi::new().expect("hid");
            let info = api.device_list().find(|i| is_melody(i)).expect("melody");
            let device = api.open_path(info.path()).expect("open");
            let mut seq = 0u16;
            write_command(&device, 0x16, &[slot], &mut seq).expect("select");
            thread::sleep(Duration::from_millis(400));
            match read_device_state(&device, &mut seq) {
                Ok(st) => println!("SELECTED slot={} gain={} band1={}Hz/{}dB band10={}Hz/{}dB", st.slot, st.global_gain, st.bands[0].freq, st.bands[0].gain, st.bands[9].freq, st.bands[9].gain),
                Err(e) => println!("SELECT READ ERR {e}"),
            }
        }
        return Ok(());
    }
    if std::env::args().any(|a| a == "--probe-slots") {
        probe_slots_cli();
        return Ok(());
    }
    if std::env::args().any(|a| a == "--probe") {
        probe_cli();
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 820.0])
            .with_min_inner_size([1180.0, 780.0]),
        ..Default::default()
    };
    eframe::run_native(
        "FiiO Support",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            let mut app = MelodyControlApp::default();
            load_settings(&mut app);
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_frame_contains_payload_crc_and_terminator() {
        let frame = command_frame(0x15, &[3], 0x1234).expect("frame should be valid");
        assert_eq!(&frame[..6], &[0xBB, 0x0B, 0x12, 0x34, 0x15, 1]);
        assert_eq!(frame[6], 3);
        assert_eq!(frame[7], crc8(&frame[..7]));
        assert_eq!(frame[8], 0xEE);
    }

    #[test]
    fn melody_write_frame_matches_reference_vector() {
        let frame =
            command_frame_with_header([0xAA, 0x0A], 0x15, &[0, 0, 0x1E, 0x03, 0xE8, 0, 0x64, 0], 0)
                .expect("write frame should be valid");
        assert_eq!(
            frame,
            [
                0xAA, 0x0A, 0, 0, 0x15, 8, 0, 0, 0x1E, 0x03, 0xE8, 0, 0x64, 0, 0xEF, 0xEE
            ]
        );
    }

    #[test]
    fn melody_band_encoding_and_global_gain_use_device_precision() {
        let band = Band {
            index: 0,
            filter_type: 0,
            freq: 1000,
            gain: 3.0,
            q: 1.0,
        };
        assert_eq!(
            encode_band(&band).expect("valid band"),
            [0, 0, 30, 3, 232, 0, 100, 0]
        );
        assert_eq!(encode_melody_global_gain(-3.8).unwrap(), [0xFF, 0xE2]);
        assert_eq!(encode_melody_global_gain(3.8).unwrap(), [0, 30]);
        assert!(encode_melody_global_gain(f64::NAN).is_err());
    }

    #[test]
    fn melody_write_rejects_unconfirmed_filter_types_and_non_user_slots() {
        let mut preset = Preset {
            device: "SNOWSKY Melody".to_owned(),
            global_gain: 0.0,
            bands: (0..10)
                .map(|index| Band {
                    index,
                    filter_type: 0,
                    freq: 1000,
                    gain: 0.0,
                    q: 1.0,
                })
                .collect(),
        };
        assert!(USER_SLOTS.contains(&160));
        assert!(!USER_SLOTS.contains(&1));
        preset.bands[0].filter_type = 3;
        assert!(validate_dac_preset(preset).is_err());
    }

    #[test]
    fn response_parser_extracts_payload_and_rejects_wrong_command() {
        let response = vec![REPORT_ID, 0xBB, 0x0B, 0, 1, 0x16, 2, 4, 5, 0x5A, 0xEE];
        assert_eq!(parse_response(&response, 0x16), Ok(vec![4, 5]));
        assert!(parse_response(&response, 0x17).is_err());
        // Firmware-style reply: payload followed by stale bytes, no CRC/0xEE.
        let fw = vec![REPORT_ID, 0xBB, 0x0B, 0, 0x6F, 0x0B, 3, 1, 3, 0, 0x28, 0xBF];
        assert_eq!(parse_response(&fw, 0x0B), Ok(vec![1, 3, 0]));
    }

    #[test]
    fn preset_validation_sorts_bands_and_rejects_duplicate_indices() {
        let preset = Preset {
            device: "SNOWSKY Melody".to_owned(),
            global_gain: 0.0,
            bands: (0..10)
                .rev()
                .map(|index| Band {
                    index,
                    filter_type: 0,
                    freq: 1000,
                    gain: 0.0,
                    q: 1.0,
                })
                .collect(),
        };
        let preset = validate_preset(preset.clone()).expect("valid preset");
        assert_eq!(preset.bands[0].index, 0);

        let mut duplicate = preset.clone();
        duplicate.bands[1].index = duplicate.bands[0].index;
        assert!(validate_preset(duplicate).is_err());

        let mut incomplete = preset;
        incomplete.bands.clear();
        assert!(validate_preset(incomplete).is_err());
    }

    #[test]
    fn response_curve_is_finite_for_valid_band() {
        let band = Band {
            index: 0,
            filter_type: 0,
            freq: 1000,
            gain: 3.0,
            q: 1.0,
        };
        assert!(response_db(&band, 1000.0).is_finite());
    }

    #[test]
    fn existing_backup_preset_is_compatible() {
        let preset = serde_json::from_str(include_str!(
            "../presets/melody-preset-backup-2026-12-15.json"
        ))
        .expect("existing preset should deserialize");
        let preset = validate_preset(preset).expect("existing preset should validate");
        assert_eq!(preset.bands.len(), 10);
        assert_eq!(preset.global_gain, -5.0);
    }
}

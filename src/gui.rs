use crate::protocol::*;
use eframe::egui;

pub fn run() -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 380.0])
            .with_title("R83 LED"),
        ..Default::default()
    };
    eframe::run_native("R83 LED", options, Box::new(|_| Ok(Box::new(App::new()))))
        .map_err(|e| anyhow::anyhow!("{e}"))
}

struct App {
    kb: Option<Keyboard>,
    cfg: Option<LightingConfig>,
    mode: u8,
    params: ModeParams,
    backed_up: bool,
    status: String,
}

impl App {
    fn new() -> Self {
        let mut app = Self {
            kb: None,
            cfg: None,
            mode: 1,
            params: ModeParams { brightness: 4, speed: 2, colorful: true },
            backed_up: false,
            status: String::new(),
        };
        app.connect();
        app
    }

    fn connect(&mut self) {
        self.cfg = None;
        let result = Keyboard::open().and_then(|kb| {
            let cfg = kb.read_lighting()?;
            cfg.validate()?;
            Ok((kb, cfg))
        });
        match result {
            Ok((kb, cfg)) => {
                self.mode = cfg.mode();
                if let Some(p) = cfg.params(self.mode) {
                    self.params = p;
                }
                self.status = format!("Conectado. Modo actual: {}", mode_name(self.mode));
                self.kb = Some(kb);
                self.cfg = Some(cfg);
            }
            Err(e) => {
                self.kb = None;
                self.status = format!("Error: {e:#}");
            }
        }
    }

    fn apply(&mut self) {
        let (Some(kb), Some(cfg)) = (&self.kb, &mut self.cfg) else { return };
        if !self.backed_up {
            match save_backup(cfg) {
                Ok(_) => self.backed_up = true,
                Err(e) => {
                    self.status = format!("No se pudo guardar la copia, no se escribe nada: {e}");
                    return;
                }
            }
        }
        cfg.set_mode(self.mode);
        cfg.set_params(self.mode, self.params);
        self.status = match kb.write_lighting(cfg) {
            Ok(()) => format!("Aplicado: {}", mode_name(self.mode)),
            Err(e) => format!("Error al escribir: {e:#}"),
        };
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Iluminación del teclado R83");
            ui.add_space(8.0);

            let connected = self.cfg.is_some();
            ui.add_enabled_ui(connected, |ui| {
                let prev_mode = self.mode;
                egui::ComboBox::from_label("Efecto")
                    .selected_text(mode_name(self.mode))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for (v, n) in MODES {
                            ui.selectable_value(&mut self.mode, *v, *n);
                        }
                    });
                if self.mode != prev_mode {
                    if let Some(p) = self.cfg.as_ref().and_then(|c| c.params(self.mode)) {
                        self.params = p;
                    }
                }

                let has_params = self.mode != 0;
                ui.add_enabled_ui(has_params, |ui| {
                    ui.add(egui::Slider::new(&mut self.params.brightness, 0..=4).text("Brillo"));
                    ui.add(egui::Slider::new(&mut self.params.speed, 0..=4).text("Velocidad"));
                    ui.checkbox(&mut self.params.colorful, "Colores arcoíris");
                });

                ui.add_space(8.0);
                if ui.button("Aplicar").clicked() {
                    self.apply();
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Reconectar").clicked() {
                    self.connect();
                }
                if ui.button("Restaurar original").clicked() {
                    let path = backup_dir().join("original.bin");
                    self.status = match (load_backup(&path), &self.kb) {
                        (Ok(cfg), Some(kb)) => match kb.write_lighting(&cfg) {
                            Ok(()) => { self.connect(); "Configuración original restaurada".into() }
                            Err(e) => format!("Error: {e:#}"),
                        },
                        (Err(e), _) => format!("Sin copia original: {e}"),
                        (_, None) => "Teclado no conectado".into(),
                    };
                }
            });

            ui.separator();
            ui.label(&self.status);
        });
    }
}

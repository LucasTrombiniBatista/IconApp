//! Iniciar com o Windows, só para o usuário atual (chave `Run`, sem administrador).

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

pub struct Autostart(HSTRING);

impl Autostart {
    pub fn new(name: &str) -> Self {
        Self(name.into())
    }

    pub fn enabled(&self) -> bool {
        let status =
            unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, &self.0, RRF_RT_REG_SZ, None, None, None) };
        status == ERROR_SUCCESS
    }

    pub fn set(&self, enabled: bool) -> Result<(), String> {
        let status = if enabled {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let command: Vec<u16> = format!("\"{}\"\0", exe.display()).encode_utf16().collect();
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    &self.0,
                    REG_SZ.0,
                    Some(command.as_ptr().cast()),
                    size_of_val(command.as_slice()) as u32,
                )
            }
        } else {
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &self.0) } {
                ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                status => status,
            }
        };
        status
            .ok()
            .map_err(|e| format!("Não consegui mudar o início com o Windows: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_on_and_off() {
        let autostart = Autostart::new(&format!("IconApp teste {}", std::process::id()));
        assert!(!autostart.enabled());
        autostart.set(true).unwrap();
        let on = autostart.enabled();
        autostart.set(false).unwrap();
        autostart.set(false).unwrap();
        assert!(on && !autostart.enabled());
    }
}

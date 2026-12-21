use std::mem::size_of;

const INPUT_KEYBOARD: u32 = 1;
const KEYEVENTF_EXTENDEDKEY: u32 = 0x0001;
const KEYEVENTF_KEYUP: u32 = 0x0002;
const KEYEVENTF_UNICODE: u32 = 0x0004;

const MAPVK_VK_TO_VSC: u32 = 0;

const VK_BACK: u16 = 0x08;
const VK_TAB: u16 = 0x09;
const VK_RETURN: u16 = 0x0D;
const VK_SHIFT: u16 = 0x10;
const VK_CONTROL: u16 = 0x11;
const VK_MENU: u16 = 0x12;
const VK_ESCAPE: u16 = 0x1B;
const VK_SPACE: u16 = 0x20;
const VK_LEFT: u16 = 0x25;
const VK_UP: u16 = 0x26;
const VK_RIGHT: u16 = 0x27;
const VK_DOWN: u16 = 0x28;
const VK_DELETE: u16 = 0x2E;

#[repr(C)]
#[derive(Clone, Copy)]
struct MouseInput {
    dx: i32,
    dy: i32,
    mouse_data: u32,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct KeybdInput {
    w_vk: u16,
    w_scan: u16,
    dw_flags: u32,
    time: u32,
    dw_extra_info: usize,
}

#[repr(C)]
union InputUnion {
    mi: MouseInput,
    ki: KeybdInput,
}

#[repr(C)]
struct Input {
    r#type: u32,
    u: InputUnion,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn SendInput(c_inputs: u32, p_inputs: *const Input, cb_size: i32) -> u32;
    fn VkKeyScanW(ch: u16) -> i16;
    fn MapVirtualKeyW(u_code: u32, u_map_type: u32) -> u32;
}

fn key_event(vk: u16, scan: u16, flags: u32) -> Input {
    Input {
        r#type: INPUT_KEYBOARD,
        u: InputUnion {
            ki: KeybdInput {
                w_vk: vk,
                w_scan: scan,
                dw_flags: flags,
                time: 0,
                dw_extra_info: 0,
            },
        },
    }
}

fn vk_to_scan(vk: u16) -> u16 {
    unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) as u16 }
}

/// 特殊キータグ名を (仮想キーコード, 拡張キーフラグが必要か) に変換する
fn parse_special_key(tag: &str) -> Option<(u16, bool)> {
    match tag.trim().to_ascii_lowercase().as_str() {
        "bs" | "backspace" => Some((VK_BACK, false)),
        "enter" | "return" => Some((VK_RETURN, false)),
        "space" => Some((VK_SPACE, false)),
        "tab" => Some((VK_TAB, false)),
        "esc" | "escape" => Some((VK_ESCAPE, false)),
        "del" | "delete" => Some((VK_DELETE, true)),
        "left" => Some((VK_LEFT, true)),
        "up" => Some((VK_UP, true)),
        "right" => Some((VK_RIGHT, true)),
        "down" => Some((VK_DOWN, true)),
        _ => None,
    }
}

fn push_virtual_key(inputs: &mut Vec<Input>, vk: u16, extended: bool) {
    let scan = vk_to_scan(vk);
    let ext_flag = if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    inputs.push(key_event(vk, scan, ext_flag));
    inputs.push(key_event(vk, scan, ext_flag | KEYEVENTF_KEYUP));
}

fn push_char(inputs: &mut Vec<Input>, ch: char) {
    let scan_res = u16::try_from(ch as u32)
        .map(|code| unsafe { VkKeyScanW(code) })
        .unwrap_or(-1);
    let vk = (scan_res & 0xFF) as u8;
    let shift_state = ((scan_res >> 8) & 0xFF) as u8;

    if scan_res != -1 && vk != 0xFF {
        let need_shift = (shift_state & 1) != 0;
        let need_ctrl = (shift_state & 2) != 0;
        let need_alt = (shift_state & 4) != 0;

        let vk_u16 = vk as u16;
        let scan = vk_to_scan(vk_u16);

        if need_shift {
            inputs.push(key_event(VK_SHIFT, vk_to_scan(VK_SHIFT), 0));
        }
        if need_ctrl {
            inputs.push(key_event(VK_CONTROL, vk_to_scan(VK_CONTROL), 0));
        }
        if need_alt {
            inputs.push(key_event(VK_MENU, vk_to_scan(VK_MENU), 0));
        }

        inputs.push(key_event(vk_u16, scan, 0));
        inputs.push(key_event(vk_u16, scan, KEYEVENTF_KEYUP));

        if need_alt {
            inputs.push(key_event(VK_MENU, vk_to_scan(VK_MENU), KEYEVENTF_KEYUP));
        }
        if need_ctrl {
            inputs.push(key_event(
                VK_CONTROL,
                vk_to_scan(VK_CONTROL),
                KEYEVENTF_KEYUP,
            ));
        }
        if need_shift {
            inputs.push(key_event(VK_SHIFT, vk_to_scan(VK_SHIFT), KEYEVENTF_KEYUP));
        }
    } else {
        let mut buf = [0u16; 2];
        for &mut unit in ch.encode_utf16(&mut buf) {
            inputs.push(key_event(0, unit, KEYEVENTF_UNICODE));
            inputs.push(key_event(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
}

/// アクティブなウィンドウ（IME入力欄）に文字列または特殊キー入力を送信する
pub fn send_text(text: &str) {
    let mut inputs: Vec<Input> = Vec::new();
    let mut rest = text;

    while !rest.is_empty() {
        // `<<` はリテラルの `<` として扱う
        if let Some(after_esc) = rest.strip_prefix("<<") {
            push_char(&mut inputs, '<');
            rest = after_esc;
            continue;
        }

        // `<Tag>` 形式の特殊キー判定
        if let Some(after_open) = rest.strip_prefix('<') {
            if let Some(close_idx) = after_open.find('>') {
                let tag = &after_open[..close_idx];
                if let Some((vk, extended)) = parse_special_key(tag) {
                    push_virtual_key(&mut inputs, vk, extended);
                    rest = &after_open[close_idx + 1..];
                    continue;
                }
            }
        }

        // 先頭1文字を通常文字として送信
        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            push_char(&mut inputs, ch);
            rest = chars.as_str();
        }
    }

    if !inputs.is_empty() {
        unsafe {
            SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                size_of::<Input>() as i32,
            );
        }
    }
}

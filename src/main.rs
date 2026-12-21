mod win_input;

use gamepad_ime::{Button, Direction, InputCombination, KeyMap, LeftThumb, RightThumb, Shift};
use gilrs::{Axis, Button as GilrsButton, Event, EventType, Gamepad, Gilrs};
use std::env;
use std::process;
use std::thread;
use std::time::Duration;

/// スティックの倒し込みを判定する閾値（0.0〜1.0）
const STICK_DEADZONE: f32 = 0.5;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("使い方: {} <keymap.csv>", args[0]);
        process::exit(1);
    }
    let keymap_path = &args[1];

    let keymap = match KeyMap::from_file(keymap_path) {
        Ok(km) => {
            println!("キーマップを読み込みました: {keymap_path}");
            km
        }
        Err(err) => {
            eprintln!("エラー: {err}");
            process::exit(1);
        }
    };

    let mut gilrs = match Gilrs::new() {
        Ok(g) => g,
        Err(err) => {
            eprintln!("ゲームパッドの初期化に失敗しました: {err}");
            process::exit(1);
        }
    };

    for (_id, gamepad) in gilrs.gamepads() {
        println!("接続中のコントローラ: {}", gamepad.name());
    }
    println!("入力待機中... 入力先のウィンドウにフォーカスを移して L2 / R2 で確定してください");

    loop {
        while let Some(Event { id, event, .. }) = gilrs.next_event() {
            match event {
                EventType::Connected => {
                    let gamepad = gilrs.gamepad(id);
                    println!("コントローラ接続: {}", gamepad.name());
                }
                EventType::Disconnected => {
                    println!("コントローラ切断");
                }
                EventType::ButtonPressed(
                    GilrsButton::LeftTrigger2 | GilrsButton::RightTrigger2,
                    _,
                ) => {
                    let gamepad = gilrs.gamepad(id);
                    let combo = read_input_combination(&gamepad);
                    let output = keymap.lookup(&combo);

                    if !output.is_empty() {
                        win_input::send_text(output);
                        println!("[送信] {:?} -> \"{}\"", combo, output);
                    } else {
                        println!("[未定義] {:?}", combo);
                    }
                }
                _ => {}
            }
        }

        thread::sleep(Duration::from_millis(5));
    }
}

fn read_input_combination(gamepad: &Gamepad) -> InputCombination {
    let l_shift = if gamepad.is_pressed(GilrsButton::LeftTrigger) {
        Shift::On
    } else {
        Shift::Off
    };
    let r_shift = if gamepad.is_pressed(GilrsButton::RightTrigger) {
        Shift::On
    } else {
        Shift::Off
    };

    let left_thumb = read_left_thumb(gamepad);
    let right_thumb = read_right_thumb(gamepad);

    InputCombination {
        left_thumb,
        l_shift,
        right_thumb,
        r_shift,
    }
}

fn read_left_thumb(gamepad: &Gamepad) -> LeftThumb {
    let lx = axis_value(gamepad, Axis::LeftStickX);
    let ly = axis_value(gamepad, Axis::LeftStickY);

    if let Some(dir) = stick_direction(lx, ly, STICK_DEADZONE) {
        return LeftThumb::Stick(dir);
    }

    if gamepad.is_pressed(GilrsButton::DPadLeft) {
        LeftThumb::Pov(Direction::Left)
    } else if gamepad.is_pressed(GilrsButton::DPadUp) {
        LeftThumb::Pov(Direction::Up)
    } else if gamepad.is_pressed(GilrsButton::DPadRight) {
        LeftThumb::Pov(Direction::Right)
    } else if gamepad.is_pressed(GilrsButton::DPadDown) {
        LeftThumb::Pov(Direction::Down)
    } else {
        LeftThumb::Neutral
    }
}

fn read_right_thumb(gamepad: &Gamepad) -> RightThumb {
    let rx = axis_value(gamepad, Axis::RightStickX);
    let ry = axis_value(gamepad, Axis::RightStickY);

    if let Some(dir) = stick_direction(rx, ry, STICK_DEADZONE) {
        return RightThumb::Stick(dir);
    }

    if gamepad.is_pressed(GilrsButton::West) {
        RightThumb::Button(Button::X)
    } else if gamepad.is_pressed(GilrsButton::North) {
        RightThumb::Button(Button::Y)
    } else if gamepad.is_pressed(GilrsButton::East) {
        RightThumb::Button(Button::B)
    } else if gamepad.is_pressed(GilrsButton::South) {
        RightThumb::Button(Button::A)
    } else {
        RightThumb::Neutral
    }
}

fn axis_value(gamepad: &Gamepad, axis: Axis) -> f32 {
    gamepad.axis_data(axis).map(|d| d.value()).unwrap_or(0.0)
}

fn stick_direction(x: f32, y: f32, deadzone: f32) -> Option<Direction> {
    if x.abs() < deadzone && y.abs() < deadzone {
        return None;
    }

    if x.abs() >= y.abs() {
        if x < 0.0 {
            Some(Direction::Left)
        } else {
            Some(Direction::Right)
        }
    } else if y > 0.0 {
        Some(Direction::Up)
    } else {
        Some(Direction::Down)
    }
}

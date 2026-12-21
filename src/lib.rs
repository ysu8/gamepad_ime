use csv::ReaderBuilder;
use serde::{Deserialize, Deserializer, de};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    Left,
    Up,
    Right,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Button {
    X,
    Y,
    B,
    A,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Shift {
    Off,
    On,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LeftThumb {
    Neutral,
    Stick(Direction),
    Pov(Direction),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RightThumb {
    Neutral,
    Stick(Direction),
    Button(Button),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct InputCombination {
    pub left_thumb: LeftThumb,
    pub l_shift: Shift,
    pub right_thumb: RightThumb,
    pub r_shift: Shift,
}

/// CSVの1行を表すデシリアライズ用レコード
#[derive(Debug, Deserialize)]
struct KeyBindingRecord {
    #[serde(deserialize_with = "de_shift")]
    l_shift: Shift,
    #[serde(deserialize_with = "de_shift")]
    r_shift: Shift,
    #[serde(deserialize_with = "de_left_thumb")]
    left_thumb: LeftThumb,
    #[serde(deserialize_with = "de_right_thumb")]
    right_thumb: RightThumb,
    output: String,
}

#[derive(Debug, Default)]
pub struct KeyMap {
    bindings: HashMap<InputCombination, String>,
}

impl KeyMap {
    /// 起動時に CSV / TXT ファイルからキー定義を読み込む
    pub fn from_file<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let content = fs::read_to_string(path.as_ref())
            .map_err(|e| format!("キー定義ファイルの読み込み失敗: {e}"))?;
        Self::parse_csv(&content)
    }

    /// CSV文字列からキー定義をパースする
    pub fn parse_csv(content: &str) -> Result<Self, String> {
        // WindowsのExcelやメモ帳で保存した際の UTF-8 BOM を除去
        let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);

        let mut rdr = ReaderBuilder::new()
            .comment(Some(b'#'))
            .from_reader(content.as_bytes());

        let mut bindings = HashMap::new();

        for result in rdr.deserialize::<KeyBindingRecord>() {
            let record = result.map_err(|e| format!("CSVパースエラー: {e}"))?;

            // output が空の行は未割り当てとしてスキップ（半角スペース " " は有効値として保持）
            if !record.output.is_empty() {
                let combo = InputCombination {
                    left_thumb: record.left_thumb,
                    l_shift: record.l_shift,
                    right_thumb: record.right_thumb,
                    r_shift: record.r_shift,
                };
                bindings.insert(combo, record.output);
            }
        }

        Ok(Self { bindings })
    }

    /// 入力に対応する文字列を返す（未定義の場合は空文字）
    pub fn lookup(&self, input: &InputCombination) -> &str {
        self.bindings.get(input).map(String::as_str).unwrap_or("")
    }
}

fn de_shift<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Shift, D::Error> {
    let s = String::deserialize(deserializer)?;
    parse_shift(&s).map_err(de::Error::custom)
}

fn de_left_thumb<'de, D: Deserializer<'de>>(deserializer: D) -> Result<LeftThumb, D::Error> {
    let s = String::deserialize(deserializer)?;
    parse_left_thumb(&s).map_err(de::Error::custom)
}

fn de_right_thumb<'de, D: Deserializer<'de>>(deserializer: D) -> Result<RightThumb, D::Error> {
    let s = String::deserialize(deserializer)?;
    parse_right_thumb(&s).map_err(de::Error::custom)
}

fn parse_shift(token: &str) -> Result<Shift, String> {
    match token.trim().to_ascii_lowercase().as_str() {
        "off" | "0" | "-" => Ok(Shift::Off),
        "on" | "1" => Ok(Shift::On),
        other => Err(format!("不正なシフト値 `{other}` (off / on を指定)")),
    }
}

fn parse_direction(token: &str) -> Result<Direction, String> {
    match token.trim() {
        "left" => Ok(Direction::Left),
        "up" => Ok(Direction::Up),
        "right" => Ok(Direction::Right),
        "down" => Ok(Direction::Down),
        other => Err(format!("不正な方向 `{other}` (left / up / right / down)")),
    }
}

fn parse_left_thumb(token: &str) -> Result<LeftThumb, String> {
    let s = token.trim().to_ascii_lowercase();
    if s == "neutral" || s == "-" {
        return Ok(LeftThumb::Neutral);
    }
    if let Some(dir) = s.strip_prefix("stick:") {
        return Ok(LeftThumb::Stick(parse_direction(dir)?));
    }
    if let Some(dir) = s.strip_prefix("pov:") {
        return Ok(LeftThumb::Pov(parse_direction(dir)?));
    }
    Err(format!(
        "不正な左入力 `{s}` (neutral / stick:<dir> / pov:<dir>)"
    ))
}

fn parse_right_thumb(token: &str) -> Result<RightThumb, String> {
    let s = token.trim().to_ascii_lowercase();
    if s == "neutral" || s == "-" {
        return Ok(RightThumb::Neutral);
    }
    if let Some(dir) = s.strip_prefix("stick:") {
        return Ok(RightThumb::Stick(parse_direction(dir)?));
    }
    if let Some(btn) = s.strip_prefix("btn:").or_else(|| s.strip_prefix("button:")) {
        let button = match btn.trim() {
            "x" => Button::X,
            "y" => Button::Y,
            "b" => Button::B,
            "a" => Button::A,
            other => return Err(format!("不正なボタン `{other}` (x / y / b / a)")),
        };
        return Ok(RightThumb::Button(button));
    }
    Err(format!(
        "不正な右入力 `{s}` (neutral / stick:<dir> / btn:<x|y|b|a>)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_deserialize_and_lookup() {
        // UTF-8 BOM・コメント行・スペース文字・カンマ文字を含むテストデータ
        let csv_data = "\u{FEFF}\
# コメント行
l_shift,r_shift,left_thumb,right_thumb,output
off,off,neutral,neutral,a
off, off, neutral, stick:left,i
off,off,stick:left,stick:left,ki
on,off,stick:up,neutral,ya
off,off,pov:up,neutral,nn
off,off,neutral,btn:a,\",\"
off,off,neutral,btn:b,\" \"
off,off,neutral,btn:x,
";

        let keymap = KeyMap::parse_csv(csv_data).expect("パースに成功するはず");

        // 基本入力
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Neutral,
                l_shift: Shift::Off,
                right_thumb: RightThumb::Neutral,
                r_shift: Shift::Off,
            }),
            "a"
        );

        // カンマ前後に空白がある行
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Neutral,
                l_shift: Shift::Off,
                right_thumb: RightThumb::Stick(Direction::Left),
                r_shift: Shift::Off,
            }),
            "i"
        );

        // シフト + スティック
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Stick(Direction::Up),
                l_shift: Shift::On,
                right_thumb: RightThumb::Neutral,
                r_shift: Shift::Off,
            }),
            "ya"
        );

        // POV入力
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Pov(Direction::Up),
                l_shift: Shift::Off,
                right_thumb: RightThumb::Neutral,
                r_shift: Shift::Off,
            }),
            "nn"
        );

        // カンマ自体の出力
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Neutral,
                l_shift: Shift::Off,
                right_thumb: RightThumb::Button(Button::A),
                r_shift: Shift::Off,
            }),
            ","
        );

        // 半角スペースの出力（トリムされて消えないこと）
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Neutral,
                l_shift: Shift::Off,
                right_thumb: RightThumb::Button(Button::B),
                r_shift: Shift::Off,
            }),
            " "
        );

        // outputが空の行・未定義の組み合わせは空文字
        assert_eq!(
            keymap.lookup(&InputCombination {
                left_thumb: LeftThumb::Neutral,
                l_shift: Shift::Off,
                right_thumb: RightThumb::Button(Button::X),
                r_shift: Shift::Off,
            }),
            ""
        );
    }

    #[test]
    fn test_invalid_token_returns_error() {
        let bad_csv = "\
l_shift,r_shift,left_thumb,right_thumb,output
off,off,stick:diagonal,neutral,a
";
        assert!(KeyMap::parse_csv(bad_csv).is_err());
    }
}

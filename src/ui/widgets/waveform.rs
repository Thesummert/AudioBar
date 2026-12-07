use std::collections::VecDeque;

use ratatui::{layout::{Constraint::{Fill, Percentage}, Layout, Rect},  widgets::{Block, Widget}};

const BUFFER_SIZE:usize = 128;
const DEFAULT_RESOLUTIN:f64 = 0.1f64;


pub struct Waveform<'a>{
    dual_mode:bool,
    wave:&'a Vec<[f32;2]>,
    data: Vec<Vec<[f64;2]>>,
    resolutin:f64,
}

    fn replace_timeline(reso:f64, data:&mut Vec<[f64;2]>) {
        for (i, item)  in data.iter_mut().enumerate() {
            item[i] = i as f64 * reso;
        }
    }

impl<'a> Waveform<'a> {
    pub fn new(dual_mode:bool, wave: &'a Vec<[f32;2]>) -> Self{
        
        // 判断单通道与双通道模式
        let data = if dual_mode {
            let mut scratch = vec![vec![[0.0f64; 2]; BUFFER_SIZE];2];
            for terms in 0..2 {
                replace_timeline(DEFAULT_RESOLUTIN, &mut scratch[terms]);
            }
            scratch
        } else {
            let mut scratch = vec![vec![[0.0f64; 2]; BUFFER_SIZE];1];
            replace_timeline(DEFAULT_RESOLUTIN, &mut scratch[0]);
            scratch
        } ;

        Self{
            dual_mode:dual_mode,
            wave:wave,
            resolutin:DEFAULT_RESOLUTIN,
            data:data,
        }
    }



    // 归一化浮点数
    fn norm(data:&mut Vec<[f64;2]>) {
        let max = data.iter().map(|item| item[1].abs()).fold(0.0f64 , f64::max);
        if max > 1e-8 {
            data.iter_mut().for_each(|item| item[1] /= max);
        }
    }

    fn collect_data(&mut self, data:&mut Vec<[f64;2]>) {
    }

    // 转化输入
    pub fn transform_input(&mut self) {
        if self.dual_mode {
            for i  in 0..2 {
            }
        }
    }
}

impl<'a> Widget for &Waveform<'a> {
    fn render(self, area: Rect, buf: &mut ratatui::prelude::Buffer)
    where
        Self: Sized {
            if self.dual_mode {
                let [left, right] = Layout::horizontal([Fill(1), Fill(1)]).areas(area);
                Block::bordered().title("Left Channel").render(left, buf);
                Block::bordered().title("Right Channel").render(right, buf);
            }
            else {
                Block::bordered().title("Waveform").render(area, buf);
            }
            
    }
}

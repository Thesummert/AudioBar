use ratatui::layout::{
    Constraint::{Fill, Length}, Layout, Rect,
};

struct AudioAreas {
     header: Rect,
     spectrum: Rect,
     waveform: Rect,
     loudness: Rect,
     footer: Rect,
}

pub struct AudioLayout {
    layout: Layout,
    area: AudioAreas,
}

impl AudioLayout {
    pub fn new(area:Rect) -> Self {
        let layout = Layout::vertical([Length(3), Fill(1), Fill(1), Length(3)]);
        let [header, spectrum, waveform,loudness,  footer] = layout.areas(area);
        Self {
            layout:layout,
            area: AudioAreas{header:header, spectrum:spectrum, waveform:waveform, footer:footer, loudness:loudness},
        }
    }

}

// 滑动缓冲区
//
pub mod SlidingBuffer {
    use std::collections::VecDeque;

    pub struct SlidingBuffer<T> {
        frames: VecDeque<T>,
        size: usize,
    }

    impl<T> SlidingBuffer<T> {
        // 创建一个新的实例
        pub fn new(size: usize) -> Self {
            assert!(size > 0, "The sliding buffer size must bigger than 0");
            Self {
                frames: VecDeque::with_capacity(size),
                size: size,
            }
        }

        pub fn is_full(&self) -> bool {
            self.frames.len() == self.size
        }

        pub fn push(&mut self, frame: T) {
            // 向末尾添加
            if self.is_full() {
                self.frames.pop_front();
            }
            self.frames.push_back(frame);
        }

        pub fn copy_buffer(&mut self, data: &mut Vec<T>) -> Result<(), String>
        where
            T: Copy,
        {
            // 将值复制到输出
            if !self.is_full() {
                return Err("The sliding buffer is not full".to_string());
            }
            data.clear();
            data.extend(self.frames.iter().copied());

            Ok(())
        }
    }
}

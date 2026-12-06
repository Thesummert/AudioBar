#[cfg(test)]
mod dsp_test {
    use AudioBar::dsp::FftChannel;

    #[test]
    fn test_fft() {
        let mut fft = FftChannel::new(12);
        let freq = vec![
            2.4f32, 3.6, 6.5, 9.8, 7.6, 7.2, 11.6, 3.2, 8.7, 9.3, 11.6, 4.6,
        ];
        fft.process(&freq).expect("FFT 处理失败");
        assert_eq!(fft.get_result().len(), freq.len());
        let result = fft.get_result();
        println!("fft result: {:?}", result);
    }
}

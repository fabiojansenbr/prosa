fn process(remote: &[f32], mic: &[f32], block: usize, mic_first: bool) -> Vec<f32> {
    let mut e = echo::Echo::default();
    let mut out = [vec![], vec![]];
    let mut emit = |input: bool, at: u64, data: &[f32]| {
        let v = &mut out[input as usize];
        v.extend_from_slice(data);
        assert_eq!(at, (v.len() / 16) as u64);
        Ok(())
    };
    for start in (0..mic.len()).step_by(block) {
        let end = (start + block).min(mic.len());
        for input in [mic_first, !mic_first] {
            let data = if input { mic } else { remote };
            e.push(input, (end / 16) as u64, &data[start..end], &mut emit)
                .unwrap();
        }
    }
    e.finish(&mut emit).unwrap();
    let [playback, result] = out;
    assert_eq!(remote, &playback);
    assert_eq!(result.len(), mic.len());
    assert!(result.iter().all(|x| x.is_finite()));
    result
}

//! O whisper.cpp visto do Rust, por meio de `native/shim.cpp`. Todo o `unsafe` da crate está aqui.
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    ptr::NonNull,
    sync::Once,
};

#[repr(C)]
struct Ctx {
    _private: [u8; 0],
}

extern "C" {
    fn ps_quiet();
    fn ps_gpu_count() -> c_int;
    fn ps_gpu(
        index: c_int,
        backend: *mut c_char,
        name: *mut c_char,
        cap: usize,
        integrated: *mut c_int,
        free: *mut u64,
        total: *mut u64,
    ) -> c_int;
    fn ps_open(path: *const c_char, gpu: c_int) -> *mut Ctx;
    fn ps_close(ctx: *mut Ctx);
    fn ps_mel(ctx: *mut Ctx, pcm: *const f32, n: c_int, threads: c_int, audio_ctx: c_int) -> c_int;
    fn ps_keep_silence(ctx: *mut Ctx) -> bool;
    fn ps_use_silence(ctx: *mut Ctx, frames: c_int) -> bool;
    fn ps_encode(
        ctx: *mut Ctx,
        threads: c_int,
        stop: extern "C" fn(*mut c_void) -> bool,
        data: *mut c_void,
    ) -> c_int;
    fn ps_decode(
        ctx: *mut Ctx,
        tokens: *const i32,
        n: c_int,
        past: c_int,
        last: c_int,
        threads: c_int,
        out: *mut f32,
    ) -> c_int;
    fn ps_tokenize(ctx: *mut Ctx, text: *const c_char, out: *mut i32, cap: c_int) -> c_int;
    fn ps_piece(ctx: *mut Ctx, token: i32, out: *mut c_char, cap: c_int) -> c_int;
    fn ps_special(ctx: *mut Ctx, out: *mut i32) -> c_int;
    fn ps_lang_token(ctx: *mut Ctx, id: c_int) -> i32;
    fn ps_lang_id(code: *const c_char) -> c_int;
}

fn quiet() {
    static ONCE: Once = Once::new();
    // SAFETY: só troca a função de registro do whisper.cpp, uma vez.
    ONCE.call_once(|| unsafe { ps_quiet() });
}

/// `PROSA_WHISPER_LOG` mostra o que o motor faz.
pub fn verbose() -> bool {
    std::env::var_os("PROSA_WHISPER_LOG").is_some()
}

/// Placa de vídeo como o ggml a descreve.
pub struct Gpu {
    pub backend: String,
    pub name: String,
    pub integrated: bool,
    pub free: u64,
    pub total: u64,
}

/// Placas na ordem em que o whisper.cpp as numera.
pub fn gpus() -> Vec<Gpu> {
    quiet();
    // SAFETY: sem argumentos; a primeira chamada procura as placas e as seguintes só leem.
    let count = unsafe { ps_gpu_count() };
    (0..count)
        .filter_map(|i| {
            let (mut backend, mut name) = ([0 as c_char; 128], [0 as c_char; 128]);
            let (mut integrated, mut free, mut total) = (0, 0, 0);
            // SAFETY: os ponteiros valem durante a chamada e `cap` é o tamanho dos dois textos,
            // que voltam terminados em zero.
            let status = unsafe {
                ps_gpu(
                    i,
                    backend.as_mut_ptr(),
                    name.as_mut_ptr(),
                    name.len(),
                    &mut integrated,
                    &mut free,
                    &mut total,
                )
            };
            let text = |b: &[c_char]| {
                // SAFETY: terminado em zero, ver acima.
                let s = unsafe { CStr::from_ptr(b.as_ptr()) };
                s.to_string_lossy().trim().to_owned()
            };
            (status == 0).then(|| Gpu {
                backend: text(&backend),
                name: text(&name),
                integrated: integrated != 0,
                free,
                total,
            })
        })
        .collect()
}

/// Tokens que não são texto.
#[derive(Debug, Clone, Copy)]
pub struct Special {
    pub vocab: usize,
    pub end: i32,
    pub start: i32,
    pub previous: i32,
    pub no_timestamps: i32,
    pub transcribe: i32,
    pub multilingual: bool,
    pub text_ctx: usize,
    pub audio_ctx: usize,
    pub languages: usize,
}

/// Um modelo na memória. As chamadas pedem `&mut self`: o whisper.cpp guarda nele o trabalho em
/// andamento.
pub struct Model {
    ctx: NonNull<Ctx>,
    pub special: Special,
    /// Notas da última chamada a [`Model::decode`]. A cópia fica aqui porque, na saída do programa,
    /// outra thread solta a memória do whisper.cpp.
    logits: Vec<f32>,
}

// SAFETY: o whisper.cpp não depende da thread que criou o modelo; só não aceita duas ao mesmo
// tempo, o que `&mut self` já impede.
unsafe impl Send for Model {}

impl Model {
    /// `gpu` é a posição em [`gpus`]; sem ela, usa o processador.
    pub fn open(path: &Path, gpu: Option<usize>) -> Option<Self> {
        quiet();
        let path = CString::new(path.to_str()?).ok()?;
        let gpu = gpu.map_or(-1, |i| i as c_int);
        // SAFETY: `path` vale durante a chamada.
        let ctx = NonNull::new(unsafe { ps_open(path.as_ptr(), gpu) })?;
        let mut v = [0i32; 12];
        // SAFETY: a função escreve exatamente doze números.
        let status = unsafe { ps_special(ctx.as_ptr(), v.as_mut_ptr()) };
        let model = Self {
            ctx,
            special: Special {
                vocab: v[0] as usize,
                end: v[1],
                start: v[2],
                previous: v[3],
                no_timestamps: v[5],
                transcribe: v[7],
                multilingual: v[8] != 0,
                text_ctx: v[9] as usize,
                audio_ctx: v[10] as usize,
                languages: v[11] as usize,
            },
            logits: vec![],
        };
        (status == 0).then_some(model)
    }

    /// Codifica uma janela inteira de 30 s que termina em silêncio e a guarda. Daí em diante, todo
    /// trecho codificado é seguido dela, mas ela só é lida com [`Model::use_silence`].
    pub fn keep_silence(&mut self, pcm: &[f32], threads: usize) -> bool {
        // SAFETY: o contexto é válido enquanto `self` existir.
        self.encode(pcm, threads, 0, &mut || false) == Some(true)
            && unsafe { ps_keep_silence(self.ctx.as_ptr()) && ps_use_silence(self.ctx.as_ptr(), 0) }
    }

    /// Os próximos passos do decodificador leem `frames` quadros do silêncio guardado.
    pub fn use_silence(&mut self, frames: usize) -> bool {
        // SAFETY: idem.
        unsafe { ps_use_silence(self.ctx.as_ptr(), frames as c_int) }
    }

    /// Prepara o áudio e roda o codificador sobre `audio_ctx` quadros de 20 ms. `stop` é consultado
    /// a cada dois níveis dele. Devolve se terminou, ou nada se falhou.
    pub fn encode(
        &mut self,
        pcm: &[f32],
        threads: usize,
        audio_ctx: usize,
        mut stop: &mut dyn FnMut() -> bool,
    ) -> Option<bool> {
        extern "C" fn ask(data: *mut c_void) -> bool {
            // SAFETY: `data` é o `stop` de quem chamou, emprestado até `ps_encode` voltar.
            let stop = unsafe { &mut *data.cast::<&mut dyn FnMut() -> bool>() };
            // Um pânico não pode atravessar o C.
            catch_unwind(AssertUnwindSafe(stop)).unwrap_or(true)
        }
        let (n, threads) = (pcm.len() as c_int, threads as c_int);
        let data: *mut &mut dyn FnMut() -> bool = &mut stop;
        // SAFETY: `pcm` e `data` valem durante as chamadas, e `n` é o tamanho de `pcm`.
        let status = unsafe {
            let ctx = self.ctx.as_ptr();
            match ps_mel(ctx, pcm.as_ptr(), n, threads, audio_ctx as c_int) {
                0 => ps_encode(ctx, threads, ask, data.cast()),
                _ => -1,
            }
        };
        (status >= 0).then_some(status == 0)
    }

    /// Lê `tokens`, que entram na posição `past`. As notas dos `last` últimos ficam em
    /// [`Model::row`]. Devolve nada se o aparelho falhou, também quando ele devolve lixo.
    pub fn decode(
        &mut self,
        tokens: &[i32],
        past: usize,
        last: usize,
        threads: usize,
    ) -> Option<()> {
        if !(1..=tokens.len()).contains(&last) || past + tokens.len() > self.special.text_ctx {
            return None;
        }
        self.logits.resize(last * self.special.vocab, 0.0);
        // SAFETY: `tokens` e `logits` valem durante a chamada, que escreve `last` linhas de `vocab`
        // números.
        let status = unsafe {
            ps_decode(
                self.ctx.as_ptr(),
                tokens.as_ptr(),
                tokens.len() as c_int,
                past as c_int,
                last as c_int,
                threads as c_int,
                self.logits.as_mut_ptr(),
            )
        };
        (status == 0 && self.logits.iter().all(|l| l.is_finite())).then_some(())
    }

    /// Notas de cada token do vocabulário para vir depois do token `i` entre os `last`.
    pub fn row(&self, i: usize) -> &[f32] {
        &self.logits[i * self.special.vocab..][..self.special.vocab]
    }

    pub fn tokenize(&mut self, text: &str) -> Vec<i32> {
        let Ok(c) = CString::new(text) else {
            return vec![];
        };
        // Um token por byte é o pior caso.
        let mut out = vec![0; text.len() + 1];
        // SAFETY: `out` tem o tamanho informado.
        let n = unsafe {
            ps_tokenize(
                self.ctx.as_ptr(),
                c.as_ptr(),
                out.as_mut_ptr(),
                out.len() as c_int,
            )
        };
        out.truncate(n.max(0) as usize);
        out
    }

    /// Bytes de um token; um caractere pode ocupar mais de um token.
    pub fn piece(&mut self, token: i32) -> Vec<u8> {
        let mut out = [0u8; 256];
        // SAFETY: `out` tem o tamanho informado.
        let n = unsafe {
            ps_piece(
                self.ctx.as_ptr(),
                token,
                out.as_mut_ptr().cast(),
                out.len() as c_int,
            )
        };
        out[..n.max(0) as usize].to_vec()
    }

    pub fn language_token(&mut self, id: usize) -> i32 {
        // SAFETY: só soma `id` a uma constante do vocabulário.
        unsafe { ps_lang_token(self.ctx.as_ptr(), id as c_int) }
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        // SAFETY: o ponteiro veio de `ps_open` e ninguém mais o tem.
        unsafe { ps_close(self.ctx.as_ptr()) }
    }
}

/// Número do idioma no Whisper, a partir do código de duas letras.
pub fn language_id(code: &str) -> Option<usize> {
    quiet();
    let code = CString::new(code).ok()?;
    // SAFETY: `code` vale durante a chamada.
    let id = unsafe { ps_lang_id(code.as_ptr()) };
    usize::try_from(id).ok()
}

/// Núcleos do processador, sem contar as threads extras de cada um.
#[cfg(windows)]
pub fn windows_cores() -> Option<usize> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetLogicalProcessorInformationEx(kind: c_int, out: *mut u32, size: *mut u32) -> c_int;
    }
    const CORE: c_int = 0;
    let mut size = 0;
    // SAFETY: sem lugar para escrever, a função só diz quantos bytes precisa.
    unsafe { GetLogicalProcessorInformationEx(CORE, std::ptr::null_mut(), &mut size) };
    let mut buffer = vec![0u32; (size as usize).div_ceil(4) + 1];
    // SAFETY: `buffer` tem ao menos `size` bytes, alinhados como a estrutura pede.
    let ok = unsafe { GetLogicalProcessorInformationEx(CORE, buffer.as_mut_ptr(), &mut size) };
    if ok == 0 {
        return None;
    }
    // Um registro por núcleo; o segundo número de cada registro é o tamanho dele em bytes.
    let (mut at, mut count) = (0, 0);
    while at < size as usize / 4 {
        at += buffer[at + 1].max(8) as usize / 4;
        count += 1;
    }
    (count > 0).then_some(count)
}

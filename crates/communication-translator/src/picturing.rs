//! A chart's picture as the renderer answers it: the bytes of a PNG, read
//! for the width and height its header names, which Matrix is told of with
//! the picture.

/// The bytes of a PNG, and the size its header names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Png {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
}

impl Png {
    /// The media type a PNG is uploaded and announced as.
    pub const MIME_TYPE: &'static str = "image/png";
    /// The file name extension a PNG is named with.
    pub const EXTENSION: &'static str = "png";
    /// The eight bytes every PNG begins with.
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
    /// The first chunk's type, which holds the width and the height.
    const HEADER: [u8; 4] = *b"IHDR";

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// In pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// In pixels.
    pub fn height(&self) -> u32 {
        self.height
    }
}

/// Why bytes are not a PNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PngRefusal {
    /// They do not begin with the PNG signature.
    Unsigned,
    /// The signature is not followed by the header chunk.
    Headless,
}

impl std::fmt::Display for PngRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            PngRefusal::Unsigned => "it does not begin with the PNG signature",
            PngRefusal::Headless => "its first chunk is not the PNG header",
        })
    }
}

/// The signature, then the header chunk: its length (four bytes), its type,
/// the width and the height, each four bytes big-endian.
impl TryFrom<Vec<u8>> for Png {
    type Error = PngRefusal;

    fn try_from(bytes: Vec<u8>) -> Result<Self, PngRefusal> {
        let Some(rest) = bytes.strip_prefix(&Self::SIGNATURE) else {
            return Err(PngRefusal::Unsigned);
        };
        let header = rest
            .get(4..16)
            .filter(|header| header[..4] == Self::HEADER)
            .ok_or(PngRefusal::Headless)?;
        let number = |at: usize| {
            u32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
        };
        let (width, height) = (number(4), number(8));
        Ok(Self {
            bytes,
            width,
            height,
        })
    }
}

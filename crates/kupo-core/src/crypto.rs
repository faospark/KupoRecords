use aes::Aes256;
use anyhow::{anyhow, Result};
use cbc::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use pbkdf2::pbkdf2_hmac;
use sha1::Sha1;

type Aes256CbcEnc = cbc::Encryptor<Aes256>;
type Aes256CbcDec = cbc::Decryptor<Aes256>;

/// Exact password bytes from `AESCryptography.cs` in Memoria / FFIX Steam:
/// Note: `AESCryptography.GetPassword()` appends two UUIDs into a `System.Security.SecureString`
/// and then calls `Encoding.UTF8.GetBytes(AESCryptography.password.ToString())`!
/// Because `SecureString` does not override `Object.ToString()`, it literally evaluates to
/// `"System.Security.SecureString"`.
const PASSWORD: &[u8] = b"System.Security.SecureString";

/// Exact salt bytes from `AESCryptography.cs`.
const SALT: &[u8] = &[3, 3, 1, 4, 7, 0, 9, 7];

/// PBKDF2 iteration count (`Rfc2898DeriveBytes` default in .NET).
const ITERATIONS: u32 = 1000;

/// Pre-derived or on-demand AES-256 key (32 bytes) and IV (16 bytes).
#[derive(Debug, Clone)]
pub struct SaveCrypto {
    key: [u8; 32],
    iv: [u8; 16],
}

impl Default for SaveCrypto {
    fn default() -> Self {
        Self::new()
    }
}

impl SaveCrypto {
    pub fn new() -> Self {
        let mut derived = [0u8; 48];
        pbkdf2_hmac::<Sha1>(PASSWORD, SALT, ITERATIONS, &mut derived);
        let mut key = [0u8; 32];
        let mut iv = [0u8; 16];
        key.copy_from_slice(&derived[0..32]);
        iv.copy_from_slice(&derived[32..48]);
        Self { key, iv }
    }

    /// Matches `SharedDataAesEncryption.GetCipherSize(Int32 plainTextSize)`.
    #[inline]
    pub fn get_cipher_size(plain_text_size: usize) -> usize {
        plain_text_size + 16 - (plain_text_size % 16)
    }

    /// Decrypts AES-256-CBC ciphertext with PKCS7 padding.
    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>> {
        if ciphertext.is_empty() || ciphertext.len() % 16 != 0 {
            return Err(anyhow!(
                "Invalid ciphertext length {} (must be a non-zero multiple of 16)",
                ciphertext.len()
            ));
        }
        let mut buf = ciphertext.to_vec();
        let decrypted = Aes256CbcDec::new(&self.key.into(), &self.iv.into())
            .decrypt_padded_mut::<Pkcs7>(&mut buf)
            .map_err(|e| anyhow!("AES-256-CBC PKCS7 unpad error: {:?}", e))?;
        Ok(decrypted.to_vec())
    }

    /// Encrypts plaintext using AES-256-CBC with PKCS7 padding.
    pub fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        let cipher_len = Self::get_cipher_size(plaintext.len());
        let mut buf = vec![0u8; cipher_len];
        buf[..plaintext.len()].copy_from_slice(plaintext);
        let encrypted = Aes256CbcEnc::new(&self.key.into(), &self.iv.into())
            .encrypt_padded_mut::<Pkcs7>(&mut buf, plaintext.len())
            .expect("buffer has sufficient capacity for PKCS7 padding");
        encrypted.to_vec()
    }
}

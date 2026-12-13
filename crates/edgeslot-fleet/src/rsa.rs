//! RS256 (RSASSA-PKCS1-v1_5 with SHA-256) signature checks for OIDC ID
//! tokens (faz-30/04a, D-202), with no new dependency: a small unsigned
//! big integer, Montgomery multiplication and modular exponentiation. Only
//! public values (keys, signatures, tokens) pass through it, so it does not
//! try to run in constant time.

/// Smallest modulus accepted.
pub const MIN_BITS: usize = 2048;
/// Largest modulus accepted (keeps the work per check bounded).
pub const MAX_BITS: usize = 8192;

/// DigestInfo of SHA-256, before the hash (RFC 8017, 9.2 note 1).
const SHA256_INFO: [u8; 19] = [
    0x30, 0x31, 0x30, 0x0d, 0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01, 0x05,
    0x00, 0x04, 0x20,
];

/// A number as little-endian 32-bit limbs, `len` limbs long.
fn limbs(be: &[u8], len: usize) -> Vec<u32> {
    let mut out = vec![0u32; len];
    for (i, b) in be.iter().rev().enumerate() {
        out[i / 4] |= u32::from(*b) << (8 * (i % 4));
    }
    out
}

fn to_be(l: &[u32], bytes: usize) -> Vec<u8> {
    let mut out = vec![0u8; bytes];
    for (i, o) in out.iter_mut().rev().enumerate() {
        *o = (l[i / 4] >> (8 * (i % 4))) as u8;
    }
    out
}

/// a >= b, same length.
fn ge(a: &[u32], b: &[u32]) -> bool {
    for i in (0..a.len()).rev() {
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    true
}

/// a -= b, same length; a >= b.
fn sub(a: &mut [u32], b: &[u32]) {
    let mut borrow = 0i64;
    for i in 0..a.len() {
        let v = i64::from(a[i]) - i64::from(b[i]) - borrow;
        borrow = i64::from(v < 0);
        a[i] = v.rem_euclid(1 << 32) as u32;
    }
}

/// Modular arithmetic for an odd modulus.
struct Mont {
    n: Vec<u32>,
    /// -n^-1 mod 2^32.
    inv: u32,
    /// R^2 mod n, R = 2^(32 k).
    r2: Vec<u32>,
}

impl Mont {
    fn new(n: Vec<u32>) -> Mont {
        // Newton: x = n0^-1 mod 2^32.
        let mut x: u32 = 1;
        for _ in 0..5 {
            x = x.wrapping_mul(2u32.wrapping_sub(n[0].wrapping_mul(x)));
        }
        let k = n.len();
        // R^2 mod n by doubling 1, 64 k times.
        let mut r = vec![0u32; k + 1];
        r[0] = 1;
        let mut nn = n.clone();
        nn.push(0);
        for _ in 0..64 * k {
            let mut carry = 0;
            for v in r.iter_mut() {
                let top = *v >> 31;
                *v = (*v << 1) | carry;
                carry = top;
            }
            if ge(&r, &nn) {
                sub(&mut r, &nn);
            }
        }
        r.truncate(k);
        Mont {
            n,
            inv: x.wrapping_neg(),
            r2: r,
        }
    }

    /// a b R^-1 mod n (CIOS).
    fn mul(&self, a: &[u32], b: &[u32]) -> Vec<u32> {
        let k = self.n.len();
        let mut t = vec![0u32; k + 2];
        for &bi in b.iter().take(k) {
            let mut c: u64 = 0;
            for j in 0..k {
                let v = u64::from(t[j]) + u64::from(a[j]) * u64::from(bi) + c;
                t[j] = v as u32;
                c = v >> 32;
            }
            let v = u64::from(t[k]) + c;
            t[k] = v as u32;
            t[k + 1] = (v >> 32) as u32;
            let m = t[0].wrapping_mul(self.inv);
            let mut c = (u64::from(t[0]) + u64::from(m) * u64::from(self.n[0])) >> 32;
            for j in 1..k {
                let v = u64::from(t[j]) + u64::from(m) * u64::from(self.n[j]) + c;
                t[j - 1] = v as u32;
                c = v >> 32;
            }
            let v = u64::from(t[k]) + c;
            t[k - 1] = v as u32;
            t[k] = t[k + 1] + (v >> 32) as u32;
        }
        let mut nn = self.n.clone();
        nn.push(0);
        let mut r = t[..=k].to_vec();
        if ge(&r, &nn) {
            sub(&mut r, &nn);
        }
        r.truncate(k);
        r
    }

    /// base^exp mod n; base < n.
    fn pow(&self, base: &[u32], exp_be: &[u8]) -> Vec<u32> {
        let k = self.n.len();
        let b = self.mul(base, &self.r2);
        let mut one = vec![0u32; k];
        one[0] = 1;
        let mut x = self.mul(&one, &self.r2);
        for byte in exp_be {
            for bit in (0..8).rev() {
                x = self.mul(&x, &x);
                if byte >> bit & 1 == 1 {
                    x = self.mul(&x, &b);
                }
            }
        }
        self.mul(&x, &one)
    }
}

/// x^e mod n as `n`'s length in bytes, or why not.
fn modpow(n_be: &[u8], x_be: &[u8], e_be: &[u8]) -> Result<Vec<u8>, String> {
    let n_be = strip(n_be);
    let bits = n_be.len() * 8 - n_be.first().map_or(8, |b| b.leading_zeros() as usize);
    if !(MIN_BITS..=MAX_BITS).contains(&bits) {
        return Err(format!("an RSA key of {bits} bits (at least {MIN_BITS})"));
    }
    if !n_be.last().is_some_and(|b| b & 1 == 1) {
        return Err("an even RSA modulus".into());
    }
    let k = n_be.len();
    let limbs_n = k.div_ceil(4);
    let n = limbs(n_be, limbs_n);
    let x_be = strip(x_be);
    if x_be.len() > k {
        return Err("a value longer than the modulus".into());
    }
    let x = limbs(x_be, limbs_n);
    if ge(&x, &n) {
        return Err("a value not below the modulus".into());
    }
    let m = Mont::new(n);
    Ok(to_be(&m.pow(&x, strip(e_be)), k))
}

fn strip(b: &[u8]) -> &[u8] {
    let i = b.iter().position(|x| *x != 0).unwrap_or(b.len());
    &b[i..]
}

/// The PKCS #1 v1.5 encoding of SHA-256(`msg`) for a `k`-byte modulus.
fn encoded(msg: &[u8], k: usize) -> Result<Vec<u8>, String> {
    let pad = k
        .checked_sub(3 + SHA256_INFO.len() + 32)
        .filter(|p| *p >= 8)
        .ok_or("modulus too short")?;
    let mut em = vec![0x00, 0x01];
    em.extend(std::iter::repeat(0xff).take(pad));
    em.push(0x00);
    em.extend_from_slice(&SHA256_INFO);
    em.extend_from_slice(&edgeslotd::sha256::digest(msg));
    Ok(em)
}

/// Whether `sig` is an RS256 signature of `msg` by the key (`n`, `e`,
/// big-endian). The signature must be exactly as long as the modulus.
pub fn verify(n: &[u8], e: &[u8], msg: &[u8], sig: &[u8]) -> Result<(), String> {
    let k = strip(n).len();
    if sig.len() != k {
        return Err("signature length does not match the key".into());
    }
    let e_val = strip(e);
    if e_val.is_empty() || e_val.len() > 4 || e_val.last().is_some_and(|b| b & 1 == 0) {
        return Err("an unusual RSA exponent".into());
    }
    let em = modpow(n, sig, e)?;
    if em == encoded(msg, k)? {
        Ok(())
    } else {
        Err("signature does not match".into())
    }
}

/// An RS256 signature with the private exponent `d` (tests: a fake
/// identity provider).
#[cfg(test)]
pub fn sign(n: &[u8], d: &[u8], msg: &[u8]) -> Vec<u8> {
    let k = strip(n).len();
    modpow(n, &encoded(msg, k).unwrap(), d).unwrap()
}

/// A 2048-bit test key (tests only): modulus and private exponent.
#[cfg(test)]
pub mod test_key {
    pub const N: &str = "a32f0d83d7a4b3c0d0eb58d89a9d47526478182a73b8cc7a5069f024846126b05c64ce202f72b6b655651fad7efa33ba04c1723bbd7827c6da563ca871542fb3f922703258636462d5c62ac7a7b56a67d5fa72938789393771ff6534487e40f231faec81b3cc8285d237d55df308102e1a7469651c8c2c626546580f5eed2533afec446bd28cd3bfedb536326290d318c126e4b340ceed125974e796ecd26ebed39e32bc7a042efa840b6edbd26e7cc6f4a1d99893649daf419b983d1bd9cdc835be9251fa892be0a03a8517b791c935a7158c6e418116bcc4b25a3995fc0e72193393f0ed8ac4ae1c9ab94bf0abd599033bbba286bcf025523e981c399abf5d";
    pub const D: &str = "1e1300a865008d81526fa164f01fdee264324eefd9fa7bb2ea299010c6d5f9d1a4818e8c977a0a8af1938cc246a5d98d25adba3e20d5e96cc855fee1635b8adc1e24f6ed0c65aafd5d1d23cabe919c7ded0d767ad28e9b7d28b513438ebdb7fdfaf09e106c60db484afd2fc55c12471b1c148acd0ff5148400dab54585eeea3d404e08bba8e4efec9d78727313c9792f3c39d2e89801c08ae241ed812ede7c0e1bc69e44c902cd7779c69e694f4956d24e415b1a0b182a16a0cfd4daebc3dd29489a224e7d9ac9f513897da11989ba8fc145075ee3f9b806d8e6b2cd4f82688302b5356ac6db59e1ab63c106cf89959b08243801e5a99f136a3c6e1b9f034021";
    pub const E: [u8; 3] = [1, 0, 1];

    pub fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::test_key::*;
    use super::*;

    #[test]
    fn rs256_signs_and_checks_and_refuses_what_it_should() {
        let (n, d) = (unhex(N), unhex(D));
        let sig = sign(&n, &d, b"header.payload");
        assert_eq!(sig.len(), 256);
        assert!(verify(&n, &E, b"header.payload", &sig).is_ok());
        assert!(verify(&n, &E, b"header.payloaD", &sig).is_err());
        let mut bad = sig.clone();
        bad[100] ^= 1;
        assert!(verify(&n, &E, b"header.payload", &bad).is_err());
        assert!(verify(&n, &E, b"header.payload", &sig[1..]).is_err());
        // Not below the modulus; an even exponent; a short key.
        assert!(verify(&n, &E, b"x", &n).is_err());
        assert!(verify(&n, &[2], b"header.payload", &sig).is_err());
        assert!(verify(&n[..128], &E, b"x", &sig[..128]).is_err());
        // A signature made by openssl (`openssl dgst -sha256 -sign`) with
        // the same key: the encoding matches the standard's.
        let ossl = unhex("476b031cfe6b1e50afe2557b0be79395efe2cff622bd0fcb7df5d62aef695f77b5046bcf71203d62373375ecb394db2909e06a4551e8865b63ab584bc222d0de88372ee4f224df9351c141914abed7fd4388cbd91be003efc3999261f29fa13b0cddfd78da03b8fd3efc6a6200f381c826bd8cd583f96537f777605f08a907adc81bd800c48a0ec84ffa6e5d9ba7edf07d4ea733c372317d4758d6bc4d0ff55cbae10f2cb74fe758f3ef5df068fecc7a2d6d594a58cd1dc7d529e0a2f072db619930848dcdabd913cb4d72a3e032dabfe7c637a8961995af846184b8362896ff98bf4ffdac4505e63d007e31d114ca627ce0484492bbfb6686156a5301db841e");
        let jwt = b"eyJhbGciOiJSUzI1NiJ9.eyJzdWIiOiJlZGdlc2xvdCJ9";
        assert!(verify(&n, &E, jwt, &ossl).is_ok());
        assert_eq!(sign(&n, &d, jwt), ossl);
        // Small numbers: 4^13 mod 497 = 445 (a textbook check of the
        // arithmetic, under the size floor, so by the inner function).
        let m = Mont::new(vec![497]);
        assert_eq!(m.pow(&[4], &[13]), vec![445]);
    }
}

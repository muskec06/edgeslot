# 03b — Etiket kapsamlı roller: panel ve kalan yüzeyler

**Amaç:** 03a'da kapsamlı çağırana kapalı kalan yolları kapsamlı hâle getirmek ve paneli kapsamlı kullanıcı için çalışır kılmak.

**Oku:** crates/edgeslot-fleet/src/{scope.rs (`scope_gate`, `scope_filter`), alerts.rs, store.rs (olaylar), groups.rs, windows.rs, approval.rs, history.rs}, web/app.js.

**Yapılacaklar**
- Olaylar: yalnız kapsamdaki cihazlar ve kapsamı içeren seçicilerle ilgili olanlar (cihaz alanı ya da konu üzerinden); dışa aktarım ve sabitleme yalnız admin.
- Uyarılar: kapsamdaki cihazlarınki; kurallar salt okunur ya da kapsam seçicisi zorunlu.
- Bekleyen onaylar, gruplar (seçici kapsamı içerir), bakım pencereleri, cihaz geçmişi/önizleme.
- Panel: kullanıcı ve anahtar formunda kapsam; üst çubukta kapsam etiketi; kapsamlı kullanıcıda gizlenen sayfalar.
- Test: kapsamlı operatör paneli açar, yalnız kendi sahasını görür (Playwright, x86).

**Kapsam dışı:** Birden çok kapsam (VEYA), kapsamlı admin, SSO grupları.

**Bitti sayılır:** Kapsamlı kullanıcıyla panelin her sayfası açılır ve başka sahanın verisini göstermez; testler yeşil.

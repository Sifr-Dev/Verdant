<div align="center">

# Verdant

**تطبيق سطح مكتب مرجعي يصنّف صور أوراق النباتات ويعرض إرشادات العلاج مع مصادرها.**

<p>
  <img alt="Rust 2021" src="https://img.shields.io/badge/RUST-2021-dea584?style=for-the-badge&logo=rust&logoColor=white&labelColor=05070a">
  <img alt="TensorFlow 2.21" src="https://img.shields.io/badge/TENSORFLOW-2.21-FF6F00?style=for-the-badge&logo=tensorflow&logoColor=white&labelColor=05070a">
  <img alt="Tests" src="https://img.shields.io/badge/TESTS-7_CARGO_%2B_9_PYTEST-39c5cf?style=for-the-badge&labelColor=05070a">
  <img alt="License MIT" src="https://img.shields.io/badge/LICENSE-MIT-2ea043?style=for-the-badge&labelColor=05070a">
  <img alt="CI" src="https://github.com/Sifr-Dev/Verdant/actions/workflows/ci.yml/badge.svg">
</p>

[English](README.md) | **العربية**

</div>

<div dir="rtl">

تطبيق سطح مكتب مرجعي يصنّف صور أوراق النباتات ويعرض إرشادات العلاج مع مصادرها.
النافذة أصلية (Rust وegui). يعمل النموذج في عملية Python محلية منفصلة، فلا
تتجمد الواجهة. هو دراسة لكيفية وضع نموذج خلف واجهة أصلية وليس منتجًا نهائيًا.

يتطلب Rust (إصدار 2021) وPython 3 وTensorFlow 2.21. غير مُعبَّأ: ابنِه من
المصدر.

يميّز المصنِّف المرفق 15 صنفًا (VGG16) ويحقق دقة 95.5% على 3,095 صورة غير
مرئية في التدريب من مجموعة بيانات عامة واحدة. توقّع دقة أقل مع صور الحقل. هو
أداة معلومات وليس تشخيصًا.

## نظرة عامة

Verdant تطبيق سطح مكتب مكتوب بـ Rust (egui/eframe مع OpenGL). يفتح صورة ورقة
نبات، يرسلها إلى عملية استدلال Python محلية، ثم يعرض احتمالات الأصناف مرتّبة
تنازليًا مع زمن الاستدلال وحالة العملية العاملة.

يفصل التطبيق الواجهة عن النموذج في عمليتين: egui في جهة، وعامل TensorFlow طويل
العمر في الجهة الأخرى، يتخاطبان كائن JSON واحدًا لكل سطر. كل تنبؤ يُقرن بقاعدة
بيانات SQLite مرفقة مع المستودع تحتوي إرشادات الأمراض ومصادرها المؤسسية. لا
متصفح ولا خادم ويب.

اسم الحزمة والثنائي ومسارات البيانات كلها `verdant`، والمستودع
`Sifr-Dev/Verdant`، وعنوان النافذة Verdant.

![Verdant يصنّف ورقة بطاطس على أنها لفحة متأخرة](assets/screenshot.png)

## القدرات الحالية

- **نافذة أصلية بلا متصفح** — eframe/egui مع خلفية OpenGL (`src/app.rs`
  و`src/main.rs`).
- **عملية عاملة طويلة العمر** — JSON-lines عبر stdin/stdout؛ تحميل النموذج
  والاستدلال لا يحجبان خيط الواجهة، والعامل المنهار أو الصامت يُبلَّغ عنه داخل
  النافذة بدل إسقاط التطبيق (`src/worker.rs` و`tests/worker_integration.rs`).
- **تنبؤات مرتّبة** — مقياس ثقة، وقائمة مرشحين قابلة للنقر، وزمن الاستدلال،
  وحالة العامل (`starting` و`ready` و`failed`) في `src/app.rs`.
- **إرشادات الأمراض** — جداول SQLite باسم `diseases` و`steps` و`sources`
  مفتاحها معرّف الصنف، مع استشهادات قابلة للنقر؛ تُبنى من
  `ml/disease_info.json` عبر `ml/build_diseases_db.py` إلى
  `artifacts/diseases.db`.
- **إدخال الصور** — مربع حوار ملفات أصلي أو مسار كوسيط:
  `verdant path/to/leaf.jpg` (`src/main.rs`).
- **مصنّف VGG16 من 15 صنفًا** — عمود ImageNet، وترويسة global average pooling،
  وضبط دقيق على مرحلتين؛ والنموذج وترتيب الأصناف والبيانات الوصفية مرفقة في
  `artifacts/model.keras` و`artifacts/class_names.json` و
  `artifacts/metadata.json`.
- **تقييم على مجموعة محجوزة** — 3,095 صورة اختبار: دقة 95.5%، وmacro F1
  0.950، وweighted F1 0.956، مع دقة/استدعاء لكل صنف ومصفوفة ارتباك
  (`artifacts/test_report.json` و`artifacts/confusion_matrix.png`).
- **تطابق المعالجة المسبقة** — وحدة واحدة تحدد تغيير الحجم و
  `preprocess_input` للتدريب والاستدلال معًا (`ml/preprocess.py`).
- **7 اختبارات Cargo** — 5 اختبارات وحدة لبروتوكول السلك ودورة حياة العامل،
  واختباران تكامليان يشغّلان العامل والنموذج الحقيقيين.
- **9 اختبارات pytest** (و3 تُتخطى عند غياب مجموعة البيانات) تغطي خط الصور،
  وكشف التكرار، وبيانات التقسيم، وبروتوكول العامل.
- **Nix flake** لسلسلة أدوات Rust ومكتبات الواجهة الرسومية وPython 3.12
  (`flake.nix`).
- **CI بتخطٍّ صريح** — مهمة Rust تطلب أن اختبار العامل التكاملي إما يشغّل
  العامل فعليًا أو يعلن سبب التخطي بدقة (`.github/workflows/ci.yml`).

## المتطلبات

- سلسلة أدوات Rust حديثة (اختُبرت بـ 1.100.0) وإصدار 2021.
- Python 3.12 وبيئة `.venv` تحتوي اعتماديات `ml/requirements.txt`
  (TensorFlow 2.21.0 وPillow وNumPy وscikit-learn وMatplotlib).
- على Linux: مكتبات egui النظامية — `libxkbcommon` و`libwayland` و`libx11`
  و`libxcursor` و`libxi` و`libxrandr` و`mesa` (تختلف الأسماء بين التوزيعات)،
  وتعريف OpenGL 3.3.
- على Windows: سلسلة أدوات Rust MSVC فقط للبناء؛ حزمة TensorFlow الرسمية هناك
  تعمل على CPU فقط، واستدلال GPU يتطلب WSL2.
- مساحة قرص كافية: النموذج المرفق نحو 60 MB، وبيئة TensorFlow قد تتجاوز
  1.5 GB.

## التثبيت

</div>

```sh
git clone https://github.com/Sifr-Dev/Verdant.git
cd Verdant
python3.12 -m venv .venv
.venv/bin/pip install -r ml/requirements.txt
cargo build --release
```

<div dir="rtl">

بديل عبر Nix (يوفر Rust ومكتبات الواجهة وPython 3.12 و`uv`):

</div>

```sh
nix develop
```

<div dir="rtl">

على التوزيعات التي تفصل حزم التطوير، ثبّت المكتبات المذكورة أعلاه قبل
`cargo build`، وإلا فسيفشل بناء `eframe` على ميزتي `wayland`/`x11` و`glow`.

الناتج: `target/release/verdant`، وهو ثنائي واحد يحتاج بجانبه `ml/` و
`artifacts/` و`.venv` (أو متغيري البيئة أدناه).

## البدء السريع

</div>

```sh
./target/release/verdant            # pick an image in the window
./target/release/verdant leaf.jpg   # or open one right away
```

<div dir="rtl">

يبحث التطبيق عن `.venv/bin/python` (أو `.venv\Scripts\python.exe` على Windows)
وعن `ml/inference_worker.py` و`artifacts/model.keras` نسبةً إلى جذر المشروع.

## الاستخدام

1. عند بدء التشغيل تُحمَّل النافذة وتظهر حالة «تحميل النموذج» حتى يبثّ العامل
   رسالة `ready`.
2. اختر صورة ورقة عبر مربع الحوار، أو مرّر المسار كوسيط أول.
3. يظهر معاينة الصورة، وحالة التحليل، ثم مقياس الثقة وقائمة المرشحين مع زمن
   الاستدلال.
4. انقر أي مرشح لعرض إرشادات ذلك الصنف: الوصف، والأعراض، والانتشار، وخطوات
   المكافحة والعلاج، والمصادر.

المدخلات المدعومة للفك: JPEG وPNG وWebP وBMP (ميزات حزمة `image` المفعّلة في
`Cargo.toml`). النموذج يعالج الصورة بعد تغيير حجمها إلى 224×224.

الواجهة بالإنجليزية حاليًا؛ لا يوجد تبديل لغة داخل التطبيق.

## الإعدادات

| المتغير | الأثر |
|---|---|
| `VERDANT_HOME` | يحدد جذر المشروع (مجلد يحتوي `ml/` و`artifacts/`) ويتجاوز كل الاكتشاف التلقائي. |
| `VERDANT_PYTHON` | يحدد مفسّر Python المستخدم لتشغيل العامل، ويتجاوز `.venv`. |
| `--model` (وسيط العامل) | يمرّره التطبيق فقط عندما يكون `artifacts/model.keras` موجودًا؛ وإلا يعتمد العامل على مساره الافتراضي. |

ترتيب اكتشاف الجذر في `project_root()`:

1. `VERDANT_HOME` إن كان مضبوطًا.
2. مجلد العمل الحالي إن احتوى `ml/inference_worker.py`.
3. جدّ مجلد الثنائي (نمط `target/release/verdant`) إن احتوى السكربت.
4. مجلد العمل الحالي كخيار أخير.

الترتيب نفسه موثّق في `src/app.rs`؛ إن نقلت الثنائي خارج شجرة المشروع فاضبط
`VERDANT_HOME` صراحةً.

## المعمارية

| المسار | المسؤولية |
|---|---|
| `src/main.rs` | إعداد النافذة ووسيط الصورة الاختياري |
| `src/app.rs` | واجهة egui، حالة التحليل، لوحة الإرشادات |
| `src/worker.rs` | عملية العامل، بروتوكول JSON-lines، دورة الحياة والأخطاء |
| `ml/inference_worker.py` | المتنبئ طويل العمر، استعلام الإرشادات، رموز الأخطاء |
| `ml/preprocess.py` | تغيير الحجم و`preprocess_input` المشتركان |
| `ml/prepare_data.py` | إزالة التكرار وإنشاء بيان تقسيم طبقي |
| `ml/train.py` | ضبط دقيق لـ VGG16 على مرحلتين |
| `ml/build_diseases_db.py` | بناء `artifacts/diseases.db` |
| `artifacts/` | النموذج، ترتيب الأصناف، البيانات الوصفية، التقارير، قاعدة الإرشادات |
| `tests/worker_integration.rs` | تشغيل العامل والنموذج الحقيقيين |
| `ml/tests/` | اختبارات خط الصور والتقسيم والبروتوكول |

### بروتوكول العامل (API داخلي)

العامل يقرأ سطر JSON واحدًا لكل طلب ويكتب سطر JSON واحدًا لكل استجابة على
stdout. التشخيصات تذهب إلى stderr فقط.

الطلبات:

</div>

```json
{"id": 1, "type": "ping"}
{"id": 2, "type": "predict", "path": "/abs/path/leaf.jpg", "top_k": 3}
{"id": 3, "type": "shutdown"}
```

<div dir="rtl">

الاستجابات:

</div>

```json
{"type": "ready", "model": "model.keras", "num_classes": 15, "classes": ["..."], "labels": ["..."], "input_size": [224, 224], "preprocessing": "PIL resize (bilinear) to 224x224, then keras.applications.vgg16.preprocess_input", "gpus": []}
{"id": 1, "type": "pong"}
{"id": 2, "type": "result", "path": "...", "original_size": {"width": 4032, "height": 3024}, "predictions": [{"index": 3, "class": "Potato___Late_blight", "label": "Potato: Late blight", "probability": 0.98, "disease": {"name": "...", "pathogen": "...", "healthy": false, "feedback": "...", "about": "...", "symptoms": "...", "spread": "...", "egypt": "...", "management": ["..."], "treatment": ["..."], "sources": [{"title": "...", "publisher": "...", "url": "..."}]}}]}
{"id": 2, "type": "error", "code": "file_not_found", "message": "no such file: /..."}
{"type": "bye"}
```

<div dir="rtl">

رموز الأخطاء: `file_not_found` و`invalid_image` و`inference_failed` و
`bad_request` و`unknown_type` و`startup_failed`.

`top_k` يجب أن يكون عددًا صحيحًا؛ والقيمة الافتراضية 3، وتُقيَّد بين 1 وعدد
الأصناف. كل تنبؤ يحمل كائن `disease` عند توفر قاعدة الإرشادات، وإلا يصل
التنبؤ بلا إرشادات مع تحذير في سجل العامل.

### قاعدة الإرشادات

ثلاثة جداول في `artifacts/diseases.db`:

- `diseases`: `class_id` (مفتاح أساسي)، `crop`، `name`، `pathogen`، `healthy`،
  `feedback`، `about`، `symptoms`، `spread`، `egypt`.
- `steps`: خطوات `management` و`treatment` مرتّبة بـ `position`.
- `sources`: عنوان وناشر ورابط لكل استشهاد، مرتّبة بـ `position`.

لإعادة البناء بعد تعديل `ml/disease_info.json`:

</div>

```sh
.venv/bin/python ml/build_diseases_db.py \
  --info ml/disease_info.json --out artifacts/diseases.db \
  --classes artifacts/class_names.json
```

<div dir="rtl">

## خط التدريب

</div>

```sh
.venv/bin/python ml/prepare_data.py \
  --raw data/raw/PlantVillage --out data/processed --seed 42

.venv/bin/python ml/train.py \
  --manifest data/processed/manifest.json --artifacts artifacts \
  --phase1-epochs 10 --phase2-epochs 6 --batch-size 32
```

الخطوة الأولى تزيل التكرار وتنشئ التقسيم الطبقي (افتراضيًا 70/15/15، البذرة 42)،
والثانية هي الضبط الدقيق على مرحلتين.

<div dir="rtl">

`prepare_data.py` يكتب بيان التقسيم، و`train.py` ينتج النموذج و`class_names.json`
و`metadata.json` وتقارير الاختبار. مجموعة PlantVillage غير مرفقة في المستودع.

## البناء والاختبار

</div>

```sh
cargo build --locked --all-targets
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
.venv/bin/python -m pytest ml/tests -q
```

<div dir="rtl">

### نتائج التحقق

</div>

```text
$ cargo test --locked --all-targets
  5 unit tests passed
  2 integration tests passed (real worker + model, 4.00 s)

$ cargo clippy --locked --all-targets -- -D warnings
  Finished (no warnings)

$ .venv/bin/python -m pytest ml/tests -q
  9 passed, 3 skipped in 25.10 s
  سبب التخطي: "dataset not present" (صور PlantVillage غير مرفقة)
```

<div dir="rtl">

CI يشغّل مهمة Rust (بناء، clippy، اختبارات وحدة، تكامل العامل مع إعلان صريح
للتخطي) ومهمة ML تثبّت Pillow وNumPy وpytest فقط وتشغّل
`ml/tests/test_prepare.py`. TensorFlow غير مثبّت في تلك المهمة: اختبارات العامل
تحتاج مجموعة بيانات ونموذجًا لا يملكهما المشغّل.

## الأداء

### دقة النموذج

من تقسيم الاختبار المحجوز في `artifacts/test_report.json` — 3,095 صورة و15
صنفًا، تقسيم طبقي 70/15/15 ببذرة 42 (تدريب 14,434 / تحقق 3,095 / اختبار
3,095):

| المقياس | القيمة |
|---|---|
| الدقة | 0.9554 |
| Macro F1 | 0.9501 |
| Weighted F1 | 0.9558 |

التفاصيل لكل صنف ومصفوفة الارتباك في `artifacts/test_report.json` و
`artifacts/confusion_matrix.png`. التدريب استخدم 16 حقبة (10 بعمود مجمّد + 6
ضبط دقيق لـ `block5`)، ودفعة 32، وأوزان أصناف متوازنة، ودقة مختلطة float16،
على بطاقة RTX 4060 واحدة (`artifacts/metadata.json`).

**هذه نتيجة على مجموعة بيانات مضبوطة.** PlantVillage صور مخبرية لورقة واحدة
على خلفية موحّدة، وتحتوي صورًا شبه مكررة تتجاوز النسخ المتطابقة التي أُزيلت.
الرقم لا يصف ظروف الحقل.

### زمن الاستدلال

دورة كاملة عبر العامل (فك ترميز JPEG، تغيير حجم، تمرير أمامي، top-k، استعلام
الإرشادات) على صورة JPEG تركيبية 512×512، و20 طلبًا متتاليًا بعد تحميل
النموذج.

- **العتاد:** AMD Ryzen 7 7435HS (8C/16T)، بلا GPU مرئي لـ TensorFlow في هذه
  البيئة، أي استدلال على CPU.
- **الطريقة:** طلب واحد لكل سطر على stdin، ومؤقت من الكتابة حتى سطر الاستجابة
  المطابق، والنموذج محمّل مرة واحدة.
- **النتيجة:** min 101.9 ms، p50 113.4 ms، p90 120.9 ms، max 209.0 ms.

الصورة تركيبية وليست ورقة حقيقية؛ القياس لكلفة خط المعالجة لا للدقة. بيئة
بـ GPU مرئي يُتوقع أن تكون أسرع، لكن ذلك لم يُقس هنا.

## القيود

- مدرَّب على PlantVillage فقط: 15 صنفًا عبر الفلفل والبطاطس والطماطم. المحاصيل
  الأخرى ونقص العناصر وأضرار الآفات خارج النطاق، وستُدفع قسرًا إلى أحد
  الأصناف الـ15.
- صور مخبرية: صور الحقل والخلفيات المعقدة وتغيّر الإضاءة غير ممثلة في التدريب
  أو التقييم.
- الصور شبه المكررة باقية في البيانات بعد إزالة المتطابقات، فالدقة المعلنة
  متفائلة حتى لمدخلات بنمط PlantVillage.
- الإرشادات مجمّعة من خدمات إرشاد ومؤسسات مصرية؛ ليست بديلًا عن مهندس زراعي
  محلي، وأمثلة المبيدات يجب أن تتبع الملصق المسجل محليًا.
- مجموعة البيانات غير مرفقة، فلا يمكن إعادة إنتاج التقسيم دون تنزيل
  PlantVillage؛ البيان والتقارير المرفقة هي سجل التشغيل.
- الاستدلال محدود بـ CPU في بيئات بلا GPU مرئي؛ لا توجد دفعات ولا تكميم ولا
  مسار ONNX.
- العامل عملية فرعية بلا عزل (sandboxing)؛ يقرأ مسار الصورة الذي يُعطى له.
- التغليف ثنائي cargo مع بيئة Python افتراضية، وليس مثبّتًا بملف واحد.

## ما لا يفعله

- مجموعة اختبار لصور الحقل وتقرير دقة صادق لظروف الحقل.
- محاصيل أكثر وأصناف غير مرضية (نقص عناصر، أضرار آفات، غير معروف).
- مسار استدلال GPU أو مكمَّم بزمن مقيس.
- إصدارات نموذج وتهيئة داخل التطبيق عند غياب النموذج.
- إصدار معبّأ (AppImage / MSI) يضم بيئة العامل.
- تحليل مجلد كامل مع تصدير CSV.
- معايرة ثقة لكل تنبؤ.

## استكشاف الأخطاء

**«Could not start the model worker».** التطبيق لم يجد مفسّر Python أو سكربت
العامل. أنشئ `.venv`، أو اضبط `VERDANT_PYTHON`، وتأكد من وجود
`ml/inference_worker.py` تحت `VERDANT_HOME`.

**العامل يخرج فورًا مع `startup_failed`.** اقرأ رسالة stderr: غالبًا نموذج
مفقود، أو `class_names.json` مفقود، أو عدم تطابق بين `input_size` في
`metadata.json` والمعالجة (224×224)، أو تعارض عدد مخرجات النموذج مع عدد
الأصناف.

**الحالة تبقى `starting` طويلًا.** التحميل الأول لـ TensorFlow بطيء، وقد يبلغ
العشرات من الثواني على CPU. إن تجاوز الطلب 180 ثانية يُبلَّغ عن مهلة في
الواجهة.

**تحذير «no disease guidance database».** التنبؤات تعمل لكن بلا لوحة إرشادات.
أعد بناء `artifacts/diseases.db` بالأمر أعلاه.

**فشل `cargo build` على مكتبات `xkbcommon` أو `wayland` أو `x11`.** ثبّت حزم
التطوير المذكورة في المتطلبات، أو استخدم `nix develop`.

**النافذة لا تظهر على Wayland.** جرّب `WINIT_UNIX_BACKEND=x11`، وتأكد من تعريف
OpenGL 3.3 ومن تشغيل compositor.

**مربع الحوار لا يفتح.** يستخدم `rfd` واجهة XDG portal على Linux؛ تأكد من
تشغيل `xdg-desktop-portal` وخدمة البوابة المناسبة لبيئتك.

**`cargo test` يتخطى اختبارات التكامل.** هذا سلوك مقصود عند غياب `.venv` أو
النموذج أو مجموعة البيانات؛ الرسالة تذكر السبب. شغّل الاختبارات بعد تجهيز
البيئة لترى «model loaded» في الخرج.

**`pytest` يتخطى 3 اختبارات.** سببها غياب صور PlantVillage، وليس عطلًا في
الكود.

**بطء شديد في الاستدلال.** لا GPU مرئي لـ TensorFlow. تحقق من
`tf.config.list_physical_devices("GPU")` ومن تعريفات CUDA، أو استخدم WSL2 على
Windows.

## روابط

- [README بالإنجليزية](README.md)
- [الترخيص MIT](LICENSE)
- ترخيص خط Inter المرفق: `assets/fonts/LICENSE-Inter.txt`

## الترخيص

MIT للكود؛ راجع [LICENSE](LICENSE). خط Inter المرفق مشمول بترخيصه في
`assets/fonts/LICENSE-Inter.txt`، وأوزان النموذج مشتقة من VGG16 المدرب مسبقًا
على ImageNet وتُوزَّع هنا لهذا المشروع.


</div>

<div align="center">

<p align="center"><img src="assets/brand/product.svg" alt="Verdant" width="64" height="64"></p>

# Verdant

**تحديد أمراض النبات من صور الأوراق داخل نافذة أصلية.**

<p>
  <img alt="Rust 2021" src="https://img.shields.io/badge/RUST-2021-dea584?style=for-the-badge&logo=rust&logoColor=white&labelColor=05070a">
  <img alt="GPUI 0.2" src="https://img.shields.io/badge/GPUI-0.2-40e080?style=for-the-badge&labelColor=05070a">
  <img alt="TensorFlow 2.21" src="https://img.shields.io/badge/TENSORFLOW-2.21-FF6F00?style=for-the-badge&logo=tensorflow&logoColor=white&labelColor=05070a">
  <img alt="Tests: 13 cargo + 12 pytest" src="https://img.shields.io/badge/TESTS-13_CARGO_%2B_12_PYTEST-39c5cf?style=for-the-badge&labelColor=05070a">
  <img alt="License MIT" src="https://img.shields.io/badge/LICENSE-MIT-2ea043?style=for-the-badge&labelColor=05070a">
  <img alt="CI" src="https://github.com/Sifr-Dev/Verdant/actions/workflows/ci.yml/badge.svg">
</p>

[English](README.md) | **العربية**

</div>

<div dir="rtl">

Verdant تطبيق سطح مكتب يفتح صورة ورقة نبات، ويصنّفها بنموذج VGG16، ويعرض
الاحتمالات مرتبة إلى جانب إرشادات علاج موثقة بمصادر مؤسسية. الواجهة مكتوبة
بـ Rust وGPUI، والنموذج يعمل في عملية Python منفصلة. لا تُحمَّل TensorFlow
داخل النافذة، ولا تتجمد الواجهة أثناء الاستدلال.

المشروع دراسة هندسية لكيفية وضع نموذج رؤية خلف واجهة سطح مكتب أصلية. ليس
منتجًا، وليس تشخيصًا زراعيًا، ولا يغني عن مهندس زراعي.

![Verdant يصنّف ورقة بطاطس على أنها لفحة متأخرة](assets/screenshot.png)

## ما هو

النافذة عرض واحد بـ GPUI: ترويسة تحمل حالة العامل وزر اختيار الصورة، الصورة
على اليسار، والتحليل المرتب على اليمين، وبطاقة إرشادات أسفلهما. عند اختيار
صورة يُرسَل مسارها إلى عامل Python دائم عبر أنبوب JSON، فيفك العامل ترميز
الصورة، ويغيّر حجمها إلى 224×224، ويطبّق المعالجة المسبقة نفسها المستخدمة في
التدريب، ويشغّل النموذج، ويعيد ثلاثة أصناف بأعلى احتمالات مع أزمنة كل مرحلة.
تقيس الواجهة زمن الرحلة كاملًا وتعرضه. يمكن اختيار الصورة من مربع حوار أصلي
أو من مسار على سطر الأوامر، وتُفك شفرة المعاينة في خيط خلفي.

يميّز المصنّف 15 صنفًا في الفلفل والبطاطس والطماطم، ويحقق دقة 95.5% على
3,095 صورة محجوزة من PlantVillage، وهي صور مختبرية لورقة واحدة على خلفية
بسيطة. تقرأ الواجهة قاعدة `artifacts/diseases.db` مباشرة، فتحصل كل واجهة
خلفية على الإرشاد نفسه ما دامت تعيد معرّفات الأصناف نفسها.

المشروع موجه لمطوّري Rust الذين يدرسون الواجهات الأصلية فوق نماذج محلية،
ولمن يقيّم GPUI كإطار تطبيقات، ولمن يريد مثالًا يعمل دون اتصال لنموذج خلف
نافذة سطح مكتب.

## هل هو جاهز للإنتاج؟

لا. هو دراسة مكتملة بمساحة صغيرة ومختبَرة.

ما أُنجز وتحقّق منه:

- النافذة، ودورة حياة العامل، وبروتوكول JSON، وقراءة الإرشادات، وحدود
  النموذج.
- 13 اختبارًا في Rust و12 اختبارًا في pytest، وclippy دون تحذيرات، وتقييم
  محجوز مسجّل في `artifacts/test_report.json`.
- قياسات زمن استجابة على هذا الجهاز، بطريقة القياس ونطاق التغيّر، في
  `docs/benchmarks.md`.

ما ليس جاهزًا للإنتاج:

- الدقة في الحقل. مجموعة البيانات مختبرية، والصور الحقلية خارج التوزيع
  المقاس.
- التغليف. لا يوجد مثبّت. الثنائي يتوقع بيئة Python 3.12 بجوار المستودع،
  والنموذج ملف مرفق حجمه 57 ميغابايت.
- الأمان. العامل عملية تابعة بلا عزل تقرأ أي مسار يُعطى لها. لا يوجد صنف
  «غير معروف»، والثقة غير معايَرة.
- الدعم. لا تحديثات ولا قياسات عن بعد ولا تقارير أعطال ولا اتفاقية خدمة.

راجع `docs/limits.md` قبل الاعتماد عليه في أي قرار يهم.

## البدء السريع

من نسخة من المستودع على Linux مع جلسة Wayland:

</div>

```sh
uv venv --python 3.12 .venv
uv pip install --python .venv/bin/python -r ml/requirements-inference.txt
cargo build --release
./target/release/verdant assets/samples/potato-late-blight.jpg
```

<div dir="rtl">

الأمران الأولان يبنيان بيئة Python. يوفّر `uv` نسخة Python 3.12 إن لم تكن
مثبتة على النظام. اعتماديات الاستدلال هي TensorFlow 2.21.0 وPillow وNumPy،
ويضيف `ml/requirements.txt` حزم التدريب (scikit-learn وMatplotlib وحزم
CUDA). حجم البيئة نحو 2.1 غيغابايت بسبب TensorFlow.

ملف النموذج مرفق في المستودع: `artifacts/model.keras` بحجم 57 ميغابايت، إلى
جانبه `class_names.json` و`metadata.json` و`diseases.db`. لا يُنزَّل شيء وقت
التشغيل. الثنائي يشغّل العامل بنفسه:

</div>

```text
.venv/bin/python ml/inference_worker.py --model artifacts/model.keras
```

<div dir="rtl">

يستبدل `VERDANT_PYTHON` مفسّر Python، ويستبدل `VERDANT_HOME` جذر المشروع.
شغّل الثنائي دون وسيط لتبدأ بنافذة فارغة وتختار صورة بزر «Open image...».
الصيغ المقبولة: JPEG وPNG وWebP وBMP.

على Linux تحتاج إلى Rust 1.85 أو أحدث، وpkg-config، وحزم تطوير Wayland وX11
(`libwayland-dev` و`libxkbcommon-dev` و`libx11-dev` و`libxcursor-dev`
و`libxi-dev` و`libxrandr-dev` على Debian وUbuntu)، وملفات تطوير fontconfig
وfreetype، وتعريف Vulkan للنافذة. يكفي تعريف برمجي مثل Mesa lavapipe.

## مخرجات حقيقية

هذا ناتج وضع الفحص الذاتي في الثنائي المصدري، وهو يفتح النافذة ويصنّف
`assets/samples/potato-late-blight.jpg` ويطبع النتيجة قبل الخروج:

</div>

```text
selftest {"status":"ok","classes":15,"device":"cpu","round_trip_ms":120.739688,"model_total_ms":115.63927499810234,"decode_ms":2.5331090146210045,"preprocess_ms":0.6511689862236381,"forward_ms":112.40312000154518,"predictions":[{"class":"Potato___Late_blight","label":"Potato: Late blight","probability":0.9999998807907104},{"class":"Tomato_Late_blight","label":"Tomato: Late blight","probability":1.263277482621561e-7},{"class":"Tomato_Early_blight","label":"Tomato: Early blight","probability":1.6843816272316126e-11}]}
```

<div dir="rtl">

والطلب نفسه عبر بروتوكول العامل:

</div>

```json
{"id": 2, "type": "result", "path": "/home/sifr/Workspaces/sifr/repos/Verdant/assets/samples/potato-late-blight.jpg", "original_size": {"width": 256, "height": 256}, "predictions": [{"index": 3, "class": "Potato___Late_blight", "probability": 0.9999998807907104}, {"index": 7, "class": "Tomato_Late_blight", "probability": 1.263277482621561e-07}, {"index": 6, "class": "Tomato_Early_blight", "probability": 1.6843816272316126e-11}], "timings": {"decode_ms": 13.692526990780607, "preprocess_ms": 2.5069979892577976, "forward_ms": 137.04494200646877, "total_ms": 154.79279099963605}, "id": 2}
```

<div dir="rtl">

![إرشادات علاج اللفحة المتأخرة مع المصادر](assets/screenshot_guidance.png)

## كيف يعمل

- `src/main.rs`: تطبيق GPUI والنافذة والخط المرفق.
- `src/app.rs`: العرض والاستطلاع ومربع الحوار ورسم الإرشادات.
- `src/backend.rs`: واجهة `ModelBackend` والأحداث والتسميات ورموز الأخطاء.
- `src/worker.rs`: العامل التابع وبروتوكول JSON ودورة حياته.
- `src/guidance.rs`: قراءة SQLite للقراءة فقط حسب معرّف الصنف.
- `ml/inference_worker.py`: متنبئ TensorFlow والأزمنة وردود الأخطاء.
- `ml/preprocess.py`: تغيير الحجم والمعالجة المسبقة المشتركة بين التدريب
  والاستدلال.
- `ml/train.py`: الضبط الدقيق على مرحلتين وتقرير الاختبار.
- `ml/build_diseases_db.py`: بناء `artifacts/diseases.db` من
  `ml/disease_info.json`.
- `artifacts/`: النموذج وترتيب الأصناف والبيانات الوصفية والتقارير وقاعدة
  الإرشادات.
- `docs/`: المعمارية والتحقق والقياسات والحدود.

عقد الواجهة الخلفية ثلاث دوال: ضع صورة في الطابور، واستطلع الأحداث، وأغلق.
التنفيذ المرفق يملك عملية Python تابعة وخيط قراءة على مخرجاتها. يمكن لتنفيذ
ثانٍ أن يستخدم ONNX Runtime أو مجموعة عمال أو خدمة بعيدة دون تعديل النافذة،
و`docs/architecture.md` يحدد ما يجب أن يقدّمه.

الوثائق الأربع متاحة أيضًا بالعربية تحت [docs/ar/](docs/ar/).

## التحقق

</div>

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
.venv/bin/python -m pytest ml/tests -q
```

<div dir="rtl">

النتيجة: 11 اختبار وحدة واختباران تكامليان في Rust، و12 اختبار pytest،
وclippy دون تحذيرات. اختبارات التكامل تشغّل العامل والنموذج الحقيقيين. تقرير
المجموعة المحجوزة يسجل دقة 95.54% وmacro F1 0.9501 وweighted F1 0.9558 على
3,095 صورة. الرقم من تقييم واحد مسجّل في `artifacts/test_report.json`،
و`docs/verification.md` يشرح التقسيم والتدريب وحدود الادعاء.

## القياسات

على هذا الجهاز (Ryzen 7 7435HS، وTensorFlow 2.21 على المعالج، دون وقت تشغيل
CUDA)، عبر 20 طلبًا في كل تشغيل وبالطريق نفسه الذي تستخدمه النافذة:

| القياس | النتيجة |
|---|---|
| زمن النموذج الكلي، الوسيط | 98.2 إلى 107.3 مللي ثانية |
| تمريرة الانتشار الأمامي، الوسيط | 97.0 إلى 105.9 مللي ثانية |
| رحلة الواجهة، الوسيط | 99.7 إلى 108.5 مللي ثانية |
| أول طلب بارد | 122.6 إلى 139.4 مللي ثانية |
| من تشغيل العامل حتى الجاهزية | 2.00 إلى 2.07 ثانية |
| رحلة النافذة، ثلاث تشغيلات | 120.7 إلى 131.3 مللي ثانية |

تضيف النافذة دورة استطلاع واحدة مدتها 16 مللي ثانية. تشغيل جرى أثناء بناءات
ثقيلة على الجهاز نفسه بلغ وسيطه 198.8 مللي ثانية؛ منافسة المعالج تضاعف الرقم.
الأوامر والجداول الكاملة وتفصيل المراحل في `docs/benchmarks.md`.

## الحدود

- 15 صنفًا في ثلاثة محاصيل فقط. أي محصول آخر يُفرَض على أحد هذه الأصناف.
- الدقة المعلنة تخص PlantVillage، وهي صور مختبرية بورقة واحدة وخلفية بسيطة،
  ولا تصف صور الحقل. تبقى صور شبه مكررة داخل المجموعة، فالدقة متفائلة حتى
  لهذا النوع من الصور.
- ثقة softmax غير معايَرة، ولا يوجد صنف «غير معروف».
- الاستدلال على المعالج فقط في هذه البيئة. بطاقة RTX 4060 موجودة لكن
  TensorFlow لا يراها لغياب وقت تشغيل CUDA.
- العامل بلا عزل، ويقرأ أي مسار يُعطى له.
- لا يوجد مثبّت ولا تغليف: ثنائي Rust وبيئة Python منفصلة.
- الإرشادات مرجع ثابت من خدمات إرشاد ومؤسسات مصرية، ويجب مطابقة المبيدات مع
  الملصق المسجل محليًا.

<p align="center"><picture><source media="(prefers-color-scheme: light)" srcset="assets/brand/lockup-horizontal-light.svg"><img src="assets/brand/lockup-horizontal-dark.svg" alt="Sifr" width="240"></picture><br><sub><a href="https://sifr.is-a.dev/p/verdant/">Verdant</a> · part of <a href="https://sifr.is-a.dev">Sifr</a></sub></p>

## الترخيص

MIT. راجع `LICENSE`.

Copyright (c) 2026 Mohamed Salahy.

خط Inter المرفق يخضع لـ `assets/fonts/LICENSE-Inter.txt`. صورة الورقة
المرفقة وبيانات التدريب من PlantVillage (Mohanty وHughes وSalathé، 2016)،
و`assets/samples/potato-late-blight.jpg` مرفقة كمدخل اختبار.

</div>

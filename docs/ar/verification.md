# التحقق

[English](../verification.md) | **العربية**

تغطي مجموعتا اختبار الشيفرة: اختبارات Rust لعقد الواجهة الخلفية والبروتوكول
والإرشادات، وpytest لعامل Python وخط أنابيب البيانات. وتأتي دقة النموذج من
تقسيم محجوز مسجّل في `artifacts/test_report.json`.

## الأوامر

شغّلها من جذر المستودع، بعد بناء البيئة الافتراضية كما في README:

```sh
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
.venv/bin/python -m pytest ml/tests -q
```

## Rust

`cargo test --all-targets` يشغّل 11 اختبار وحدة واختبارين تكامليين.

```text
running 11 tests
test backend::tests::labels_read_like_sentences ... ok
test backend::tests::wire_codes_map_to_error_classes ... ok
test backend::tests::model_info_resolves_class_indices ... ok
test worker::tests::parses_error_without_id ... ok
test worker::tests::poll_reports_a_dead_backend_only_once ... ok
test worker::tests::parses_result_with_ranked_predictions_and_timings ... ok
test worker::tests::parses_ready_message ... ok
test worker::tests::rejects_unknown_and_malformed_messages ... ok
test guidance::tests::unknown_class_has_no_guidance ... ok
test guidance::tests::guidance_carries_ordered_steps_and_sources ... ok
test guidance::tests::every_bundled_class_has_guidance ... ok

test result: ok. 11 passed; 0 failed
```

تغطي اختبارات الوحدة اشتقاق التسميات، وتعيين رموز الخطأ الشبكية، وتحليل
البروتوكول، وتقرير الخروج مرة واحدة فقط، وأن كل واحد من معرّفات الأصناف الـ15
يُحلّ إلى إرشاد فيه مصدر واحد على الأقل.

اختبارات التكامل تشغّل عامل Python الحقيقي وتحمّل النموذج الحقيقي:

```text
running 2 tests
test worker_reports_missing_file_as_structured_error ... ok
test worker_handshake_and_prediction ... ok

test result: ok. 2 passed; 0 failed; finished in 5.01s
```

`worker_handshake_and_prediction` يفحص مصافحة الجاهزية، ومعرّفات الأصناف الـ15،
وتنبؤًا حقيقيًا على `assets/samples/potato-late-blight.jpg`، والترتيب، ونطاق
الاحتمال، والأزمنة المبلّغ عنها، وقراءة الإرشاد للصنف المتنبأ به. ويفحص اختبار
الملف المفقود أن مسارًا سيئًا يصبح خطأ `file_not_found` منظمًا بدل الانهيار.

`cargo clippy --all-targets -- -D warnings` ينتهي دون تحذيرات من هذه الحزمة.

## Python

```text
$ .venv/bin/python -m pytest ml/tests -q
............                                                             [100%]
12 passed in 25.67s
```

تغطي المجموعة إعداد مجموعة البيانات، وكشف التكرار، وملفات التقسيم، وبروتوكول
العامل، والـping، والاحتمالات المرتبة، والأزمنة، والملفات المفقودة، والمسارات
التي فيها مسافات ومحارف غير ASCII، والطلبات المشوّهة، والأنواع غير المعروفة،
والإغلاق. وتستخدم اختبارات العامل صورة العينة المرفقة، فتعمل دون مجموعة البيانات.

## ادعاء الدقة

يسجّل `artifacts/test_report.json` دقة 95.54% على 3,095 صورة محجوزة:

| المقياس | القيمة |
|---|---|
| الدقة | 0.9554119547657512 |
| Macro F1 | 0.950138860675358 |
| Weighted F1 | 0.9558073383102005 |
| صور الاختبار | 3,095 |
| الأصناف | 15 |

كيف أُنتج الرقم، من `ml/prepare_data.py` و`ml/train.py` و`artifacts/metadata.json`:

1. صور PlantVillage للفلفل والبطاطس والطماطم فقط: 20,624 صورة في 15 صنفًا.
   وأُزيلت النسخ المكررة التامة قبل التقسيم.
2. تقسيم طبقي 70/15/15 بالبذرة 42: 14,434 تدريب، و3,095 تحقق، و3,095 اختبار.
3. VGG16 بأوزان ImageNet ودون رأس، ورأس تجميع متوسط عام، و10 حقبات والعمود
   الفقري مجمّد، ثم 6 حقبات و`block5` غير مجمّد. الحزمة 32، وأوزان أصناف
   متوازنة، وfloat16 مختلط، وقلب أفقي، ودوران وتكبير صغيران للتدريب فقط.
4. تقييم النموذج النهائي على تقسيم الاختبار مرة واحدة، مكتوبًا في
   `artifacts/test_report.json`. و`artifacts/confusion_matrix.png` مصفوفة الالتباس
   للتشغيل نفسه، و`artifacts/metadata.json` يسجّل البيئة والمعاملات الفائقة.

مجموعة البيانات غير مرفقة. فالتقرير ومصفوفة الالتباس وترتيب الأصناف والبيانات
الوصفية هي سجل التشغيل؛ ولا يمكن إعادة التقسيم دون تنزيل PlantVillage وإعادة بناء
الملف.

## فحص نقطي مستقل

العينة المرفقة صورة PlantVillage موسومة `Potato___Late_blight`. وهي ليست جزءًا من
التقسيم المرفق ولا من بيان التدريب. وتشغيل العامل عليها يعيد:

```json
{"predictions": [
  {"index": 3, "class": "Potato___Late_blight", "probability": 0.9999998807907104},
  {"index": 7, "class": "Tomato_Late_blight", "probability": 1.263277482621561e-07},
  {"index": 6, "class": "Tomato_Early_blight", "probability": 1.6843816272316126e-11}
]}
```

هذا تصنيف صحيح واحد، وليس قياس دقة. وهو يؤكد أن النموذج المرفق ومسار المعالجة
المسبقة وترتيب الأصناف تتفق على صورة لم يُدرَّب النموذج عليها.

## الفحص الذاتي للواجهة

للثنائي وضع تحقق يفتح نافذة GPUI الحقيقية، وينتظر العامل، ويصنّف صورة واحدة،
ويطبع النتيجة بصيغة JSON:

```sh
WAYLAND_DISPLAY=wayland-1 \
VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
VERDANT_SELFTEST=1 ./target/release/verdant assets/samples/potato-late-blight.jpg
```

```json
selftest {"status":"ok","classes":15,"device":"cpu","round_trip_ms":120.739688,"model_total_ms":115.63927499810234,"decode_ms":2.5331090146210045,"preprocess_ms":0.6511689862236381,"forward_ms":112.40312000154518,"predictions":[{"class":"Potato___Late_blight","label":"Potato: Late blight","probability":0.9999998807907104},{"class":"Tomato_Late_blight","label":"Tomato: Late blight","probability":1.263277482621561e-7},{"class":"Tomato_Early_blight","label":"Tomato: Early blight","probability":1.6843816272316126e-11}]}
```

الأرقام في [benchmarks.md](benchmarks.md). ويُستخدم الوضع للتحقق من النافذة على
مركّب Wayland بلا رأس؛ ويخرج بعد نتيجة واحدة.

## التكامل المستمر

`.github/workflows/ci.yml` يشغّل مهمتين. مهمة Rust تبني كل الأهداف، وتشغّل clippy
بوصف التحذيرات أخطاء، وتشغّل اختبارات الوحدة، وتشترط أن يبدأ اختبار تكامل العامل
العامل الحقيقي أو يذكر في السجل أن البيئة الافتراضية أو النموذج مفقود. ومهمة ML
تثبّت Pillow وNumPy وpytest فقط، وتشغّل اختبارات إعداد البيانات؛ ولا تُثبَّت
TensorFlow هناك، فاختبارات العامل ليست جزءًا من CI.

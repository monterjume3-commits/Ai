# Local AI ในแอป (llama.cpp)

แอปรัน `llama-server` ในเครื่องแล้วลงทะเบียนเป็นผู้ให้บริการ "Local AI (ในเครื่อง)" ให้เอง
(OpenAI-compatible ที่ `http://127.0.0.1:18080/v1`)

ใช้งาน: ตั้งค่า → แท็บ **Local AI** → ดาวน์โหลดโมเดล → กด **เริ่ม** → เลือกผู้ให้บริการนี้ในแชท

## ที่มาของ llama-server
- **APK**: workflow `android-apk.yml` บิลด์ llama.cpp (MIT) จาก release ล่าสุด แล้วแพ็กเป็น `libllama_server.so`
  ใน APK (ต้องบิลด์ใหม่ทั้ง APK ครั้งแรกใช้เวลานานขึ้น ครั้งต่อไปใช้ cache)
- **Termux/เดสก์ท็อป**: ใช้ `llama-server` ที่อยู่ใน PATH หรือไฟล์ที่ตั้งใน `RYZEX_LLAMA_SERVER`

## โมเดล
เก็บที่ `<data_dir>/models/*.gguf` รายการดาวน์โหลดมีเฉพาะโมเดลลิขสิทธิ์ Apache-2.0
ส่วนไฟล์อื่นวางลิงก์ https ตรงมาที่ไฟล์ .gguf หรือใส่ path ไฟล์ที่มีอยู่แล้วได้
โมเดลที่ตั้งชื่อไฟล์ได้เฉพาะ a-z 0-9 - _ .

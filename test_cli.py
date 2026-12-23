import runpy
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
import unittest
import time

oi = runpy.run_path(str(Path(__file__).with_name("oi")))


class TestCli(unittest.TestCase):
    def test_project(self):
        with TemporaryDirectory() as d:
            d = Path(d)
            (d / "oi-a.root").write_text("/")
            (d / "oi-b.root").write_text("/home/a")
            p = Path("/home/a/文件 x")
            self.assertEqual(oi["mailbox"](d, Path("/"), p), d / "oi-a")
            with self.assertRaises(ValueError):
                oi["mailbox"](d, None, p)
            with self.assertRaises(ValueError):
                oi["mailbox"](d, Path("/home/b"), p)

    def test_send(self):
        with TemporaryDirectory() as d:
            base = Path(d) / "oi-x"
            path = Path("/项目/hello world.cpp")

            def plugin():
                req = base.with_suffix(".request")
                for _ in range(100):
                    if req.exists():
                        break
                    time.sleep(0.01)
                nonce, _, file = req.read_text().partition("\n")
                if file == str(path):
                    base.with_suffix(".ack").write_text(nonce + "\nok")

            worker = Thread(target=plugin)
            worker.start()
            oi["send"](base, path)
            worker.join()
            self.assertFalse(base.with_suffix(".request").exists())
            base.with_suffix(".ack").write_text("stale\nok")
            with self.assertRaises(ValueError):
                oi["send"](base, path, 0.08)
            self.assertFalse(base.with_suffix(".request").exists())


if __name__ == "__main__":
    unittest.main()

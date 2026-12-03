import importlib.util
import pathlib
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("measure", pathlib.Path(__file__).with_name("measure_standalone_resolver.py"))
measure = importlib.util.module_from_spec(spec)
spec.loader.exec_module(measure)

class MeasurementTest(unittest.TestCase):
    def test_success_and_failure_do_not_return_private_payload(self):
        with tempfile.TemporaryDirectory() as tmp:
            executable = pathlib.Path(tmp) / "helper"
            executable.write_text('#!/bin/sh\necho \'{"ok":true,"load_url":"SECRET"}\'\n')
            executable.chmod(0o700)
            report = measure.measure(executable, "https://example.test/private")
            self.assertEqual(report[0], "ok")
            self.assertNotIn("SECRET", repr(report))
            self.assertNotIn("private", repr(report))
            executable.write_text("#!/usr/bin/env python3\nimport json\nprint(json.dumps({'ok': True, 'data': 'x' * 200000}))\n")
            self.assertEqual(measure.measure(executable, "secret")[0], "ok", "large helper output must not block the pipe")
            executable.write_text('#!/bin/sh\necho \'{"ok":false}\'\n')
            report = measure.measure(executable, "https://example.test/private")
            self.assertEqual(report[0], "resolve_failed")

if __name__ == "__main__":
    unittest.main()

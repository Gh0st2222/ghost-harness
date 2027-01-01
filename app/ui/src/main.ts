import '@fontsource-variable/hanken-grotesk';
import { mount } from 'svelte';
import App from './App.svelte';
import './app.css';
import './blood.css';

export default mount(App, { target: document.getElementById('app')! });
